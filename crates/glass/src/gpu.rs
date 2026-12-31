//! The Direct3D 11 device and the small vocabulary the renderer uses: textures with levels, full-screen passes.

use windows::core::{Error, Interface, Result, HRESULT};
use windows::Win32::Foundation::{E_FAIL, HMODULE, LUID};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_11_0, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

pub fn fail(what: &str) -> Error {
    Error::new(E_FAIL, what)
}

/// The vendor id of Intel, for drawing test images away from the dedicated card.
pub const INTEL: u32 = 0x8086;

#[derive(Clone)]
pub struct Gpu {
    pub device: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    pub luid: LUID,
    pub name: String,
    vs: ID3D11VertexShader,
    smooth: ID3D11SamplerState,
    point: ID3D11SamplerState,
}

/// One texture with its views: one to read all the levels, one to draw on each level.
#[derive(Clone)]
pub struct Tex {
    pub tex: ID3D11Texture2D,
    pub srv: ID3D11ShaderResourceView,
    pub levels: Vec<ID3D11RenderTargetView>,
    /// reads a single level, for drawing one level of a texture from another level of the same texture
    pub each: Vec<ID3D11ShaderResourceView>,
    pub width: u32,
    pub height: u32,
}

impl Tex {
    pub fn size(&self, level: usize) -> (u32, u32) {
        ((self.width >> level).max(1), (self.height >> level).max(1))
    }
}

pub fn factory() -> Result<IDXGIFactory6> {
    unsafe { CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)) }
}

pub(crate) fn text16(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}

/// The first adapter of a vendor.
pub fn adapter_of(vendor: u32) -> Option<IDXGIAdapter1> {
    let f = factory().ok()?;
    for i in 0.. {
        let a = unsafe { f.EnumAdapters1(i) }.ok()?;
        if unsafe { a.GetDesc1() }.is_ok_and(|d| d.VendorId == vendor) {
            return Some(a);
        }
    }
    None
}

impl Gpu {
    /// `None` is the software rasterizer.
    pub fn new(adapter: Option<&IDXGIAdapter1>) -> Result<Gpu> {
        let mut device = None;
        let mut ctx = None;
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
        unsafe {
            let (kind, a) = match adapter {
                Some(a) => (D3D_DRIVER_TYPE_UNKNOWN, Some(a.cast::<IDXGIAdapter>()?)),
                None => (D3D_DRIVER_TYPE_WARP, None),
            };
            D3D11CreateDevice(a.as_ref(), kind, HMODULE::default(), flags, Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut ctx))?;
        }
        let device = device.ok_or_else(|| fail("no device"))?;
        let ctx = ctx.ok_or_else(|| fail("no context"))?;
        let desc = unsafe { device.cast::<IDXGIDevice>()?.GetAdapter()?.GetDesc()? };

        let sampler = |filter| -> Result<ID3D11SamplerState> {
            let d = D3D11_SAMPLER_DESC {
                Filter: filter,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                MaxLOD: f32::MAX,
                MaxAnisotropy: 1,
                ComparisonFunc: D3D11_COMPARISON_NEVER,
                ..Default::default()
            };
            let mut s = None;
            unsafe { device.CreateSamplerState(&d, Some(&mut s))? };
            s.ok_or_else(|| fail("no sampler"))
        };
        let smooth = sampler(D3D11_FILTER_MIN_MAG_MIP_LINEAR)?;
        let point = sampler(D3D11_FILTER_MIN_MAG_MIP_POINT)?;
        let mut vs = None;
        unsafe { device.CreateVertexShader(include_bytes!(concat!(env!("OUT_DIR"), "/vs_full.cso")), None, Some(&mut vs))? };
        Ok(Gpu { vs: vs.ok_or_else(|| fail("no vertex shader"))?, smooth, point, luid: desc.AdapterLuid, name: text16(&desc.Description), device, ctx })
    }

    /// For test images: the integrated card when there is one, else software.
    pub fn away_from_the_big_card() -> Result<Gpu> {
        match adapter_of(INTEL) {
            Some(a) => Gpu::new(Some(&a)).or_else(|_| Gpu::new(None)),
            None => Gpu::new(None),
        }
    }

    /// For the little that has to be quick on every computer: the first card that `serves`, the integrated one before the others
    /// and software after them all.
    pub fn quiet(serves: impl Fn(&Gpu) -> bool) -> Result<Gpu> {
        let f = factory()?;
        let all = (0..).map_while(|i| unsafe { f.EnumAdapters1(i) }.ok());
        adapter_of(INTEL).into_iter().chain(all).filter_map(|a| Gpu::new(Some(&a)).ok()).find(&serves).map_or_else(|| Gpu::new(None), Ok)
    }

    /// Another handle to the same device, for a thread that only creates things with it.
    pub fn share(&self) -> Gpu {
        Gpu { device: self.device.clone(), ctx: self.ctx.clone(), luid: self.luid, name: self.name.clone(), vs: self.vs.clone(), smooth: self.smooth.clone(), point: self.point.clone() }
    }

    pub fn pixel_shader(&self, code: &[u8]) -> Result<ID3D11PixelShader> {
        let mut s = None;
        unsafe { self.device.CreatePixelShader(code, None, Some(&mut s))? };
        s.ok_or_else(|| fail("no pixel shader"))
    }

    /// `levels` 0 means all of them.
    pub fn texture(&self, width: u32, height: u32, format: DXGI_FORMAT, levels: u32) -> Result<Tex> {
        let (width, height) = (width.max(1), height.max(1));
        let most = 32 - width.max(height).leading_zeros();
        let levels = if levels == 0 { most } else { levels.min(most) };
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: levels,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: if levels > 1 { D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32 } else { 0 },
        };
        let mut tex = None;
        unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut tex))? };
        let tex = tex.ok_or_else(|| fail("no texture"))?;
        let mut srv = None;
        unsafe { self.device.CreateShaderResourceView(&tex, None, Some(&mut srv))? };
        let mut rtvs = Vec::new();
        let mut each = Vec::new();
        for level in 0..levels {
            let rd = D3D11_RENDER_TARGET_VIEW_DESC {
                Format: format,
                ViewDimension: D3D11_RTV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_RENDER_TARGET_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_RTV { MipSlice: level } },
            };
            let mut r = None;
            unsafe { self.device.CreateRenderTargetView(&tex, Some(&rd), Some(&mut r))? };
            rtvs.push(r.ok_or_else(|| fail("no target"))?);
            let sd = D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: format,
                ViewDimension: windows::Win32::Graphics::Direct3D::D3D11_SRV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: level, MipLevels: 1 } },
            };
            let mut s = None;
            unsafe { self.device.CreateShaderResourceView(&tex, Some(&sd), Some(&mut s))? };
            each.push(s.ok_or_else(|| fail("no view"))?);
        }
        Ok(Tex { tex, srv: srv.ok_or_else(|| fail("no view"))?, levels: rtvs, each, width, height })
    }

    /// A texture from pixels in memory (8 bits, BGRA), read as sRGB or as it is.
    pub fn picture(&self, width: u32, height: u32, bgra: &[u8], srgb: bool) -> Result<Tex> {
        assert!(bgra.len() >= (width * height * 4) as usize);
        let t = self.texture(width, height, if srgb { DXGI_FORMAT_B8G8R8A8_UNORM_SRGB } else { DXGI_FORMAT_B8G8R8A8_UNORM }, 1)?;
        unsafe { self.ctx.UpdateSubresource(&t.tex, 0, None, bgra.as_ptr() as _, width * 4, 0) };
        Ok(t)
    }

    pub fn constants<T: bytemuck::Pod>(&self) -> Result<ID3D11Buffer> {
        let d = D3D11_BUFFER_DESC {
            ByteWidth: (std::mem::size_of::<T>() as u32).div_ceil(16) * 16,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            ..Default::default()
        };
        let mut b = None;
        unsafe { self.device.CreateBuffer(&d, None, Some(&mut b))? };
        b.ok_or_else(|| fail("no buffer"))
    }

    pub fn write<T: bytemuck::Pod>(&self, buffer: &ID3D11Buffer, value: &T) -> Result<()> {
        let bytes = bytemuck::bytes_of(value);
        unsafe {
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m))?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), m.pData as *mut u8, bytes.len());
            self.ctx.Unmap(buffer, 0);
        }
        Ok(())
    }

    /// Draws one pass over the whole target.
    pub fn pass(&self, target: &ID3D11RenderTargetView, size: (u32, u32), ps: &ID3D11PixelShader, textures: &[Option<ID3D11ShaderResourceView>], buffers: &[Option<ID3D11Buffer>]) {
        const NONE: [Option<ID3D11ShaderResourceView>; 8] = [const { None }; 8];
        unsafe {
            let c = &self.ctx;
            // a texture cannot be read and drawn on at the same time: let go of the ones from the pass before
            c.PSSetShaderResources(0, Some(&NONE));
            c.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: size.0 as f32, Height: size.1 as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.VSSetShader(&self.vs, None);
            c.PSSetShader(ps, None);
            c.PSSetSamplers(0, Some(&[Some(self.smooth.clone()), Some(self.point.clone())]));
            c.PSSetConstantBuffers(0, Some(buffers));
            c.PSSetShaderResources(0, Some(textures));
            c.Draw(3, 0);
        }
    }

    pub fn clear(&self, target: &ID3D11RenderTargetView, color: [f32; 4]) {
        unsafe { self.ctx.ClearRenderTargetView(target, &color) };
    }

    /// Calculates the smaller levels of a picture.
    pub fn shrink(&self, tex: &Tex) {
        unsafe { self.ctx.GenerateMips(&tex.srv) };
    }

    /// Reads a level back to memory (tests and proofs; it waits for the GPU).
    pub fn read(&self, tex: &ID3D11Texture2D) -> Result<(u32, u32, Vec<u8>)> {
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default();
            tex.GetDesc(&mut d);
            let bytes = if d.Format == DXGI_FORMAT_R16G16B16A16_FLOAT { 8 } else { 4 };
            let sd = D3D11_TEXTURE2D_DESC { MipLevels: 1, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0, ..d };
            let mut s = None;
            self.device.CreateTexture2D(&sd, None, Some(&mut s))?;
            let s = s.ok_or_else(|| fail("no staging texture"))?;
            self.ctx.CopySubresourceRegion(&s, 0, 0, 0, 0, tex, 0, None);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&s, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let row = d.Width as usize * bytes;
            let mut out = Vec::with_capacity(row * d.Height as usize);
            for y in 0..d.Height as usize {
                out.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), row));
            }
            self.ctx.Unmap(&s, 0);
            Ok((d.Width, d.Height, out))
        }
    }
}

/// True when the error means the graphics card went away (driver update, sleep, card removed) and everything must be
/// created again.
pub fn lost(code: HRESULT) -> bool {
    [DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET, DXGI_ERROR_DEVICE_HUNG, DXGI_ERROR_DRIVER_INTERNAL_ERROR].contains(&code)
}

/// Measures how long the card itself takes to draw a frame, without making anybody wait: each answer is read some
/// frames later, when it is ready. Only the proofs use it.
pub struct Meter {
    slots: Vec<Slot>,
    next: usize,
    /// milliseconds, one for each frame that was measured
    pub times: Vec<f32>,
}

struct Slot {
    sure: ID3D11Query,
    from: ID3D11Query,
    to: ID3D11Query,
    busy: bool,
}

impl Meter {
    pub fn new(gpu: &Gpu) -> Result<Meter> {
        let query = |kind| -> Result<ID3D11Query> {
            let mut q = None;
            unsafe { gpu.device.CreateQuery(&D3D11_QUERY_DESC { Query: kind, MiscFlags: 0 }, Some(&mut q))? };
            q.ok_or_else(|| fail("no query"))
        };
        let slot = || -> Result<Slot> { Ok(Slot { sure: query(D3D11_QUERY_TIMESTAMP_DISJOINT)?, from: query(D3D11_QUERY_TIMESTAMP)?, to: query(D3D11_QUERY_TIMESTAMP)?, busy: false }) };
        Ok(Meter { slots: (0..8).map(|_| slot()).collect::<Result<_>>()?, next: 0, times: Vec::new() })
    }

    pub fn begin(&mut self, gpu: &Gpu) {
        self.collect(gpu);
        let s = &self.slots[self.next];
        if !s.busy {
            unsafe {
                gpu.ctx.Begin(&s.sure);
                gpu.ctx.End(&s.from);
            }
        }
    }

    pub fn end(&mut self, gpu: &Gpu) {
        let s = &mut self.slots[self.next];
        if !s.busy {
            unsafe {
                gpu.ctx.End(&s.to);
                gpu.ctx.End(&s.sure);
            }
            s.busy = true;
            self.next = (self.next + 1) % self.slots.len();
        }
    }

    fn collect(&mut self, gpu: &Gpu) {
        for s in self.slots.iter_mut().filter(|s| s.busy) {
            let mut sure = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
            let (mut from, mut to) = (0u64, 0u64);
            let flag = D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32;
            let read = |q: &ID3D11Query, out: *mut std::ffi::c_void, size: u32| unsafe {
                // S_FALSE is "not yet", and the safe wrapper would call it a success
                let vt = windows::core::Interface::vtable(&gpu.ctx);
                (vt.GetData)(windows::core::Interface::as_raw(&gpu.ctx), windows::core::Interface::as_raw(q), out, size, flag) == windows::core::HRESULT(0)
            };
            if read(&s.sure, &mut sure as *mut _ as _, std::mem::size_of_val(&sure) as u32) && read(&s.from, &mut from as *mut _ as _, 8) && read(&s.to, &mut to as *mut _ as _, 8) {
                s.busy = false;
                if !sure.Disjoint.as_bool() && sure.Frequency > 0 && to >= from {
                    self.times.push(((to - from) as f64 / sure.Frequency as f64 * 1000.0) as f32);
                }
            }
        }
    }
}
