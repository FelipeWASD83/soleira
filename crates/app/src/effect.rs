//! The one effect the frosted styles need: a color matrix that the compositor of Windows applies to what is behind. It
//! runs inside Windows, so a still background costs nothing and a moving one costs no frame of ours.
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::*;
use windows::UI::Composition::{CompositionBrush, CompositionEffectSourceParameter, Compositor};
use windows::Win32::Foundation::{E_BOUNDS, E_NOTIMPL};
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::core::*;

/// Rows are what comes in (red, green, blue, alpha, one) and columns what goes out.
pub type Matrix = [[f32; 4]; 5];

const COLOR_MATRIX: GUID = GUID::from_u128(0x921f03d6_641c_47df_852d_b4bb6153ae11);
const RED: f32 = 0.2126;
const GREEN: f32 = 0.7152;
const BLUE: f32 = 0.0722;

/// What is behind with more or less color, times `much`, plus a fixed color.
pub fn wash(saturation: f32, much: f32, plus: [f32; 3]) -> Matrix {
    let gray = [RED, GREEN, BLUE].map(|v| v * (1.0 - saturation) * much);
    let own = saturation * much;
    let mut m = [[0.0; 4]; 5];
    for (i, row) in m.iter_mut().take(3).enumerate() {
        for (j, v) in row.iter_mut().take(3).enumerate() {
            *v = gray[i] + if i == j { own } else { 0.0 };
        }
    }
    m[4] = [plus[0], plus[1], plus[2], 1.0];
    m
}
/// A plain color whose strength follows the light behind: `slope * light + from`.
pub fn support(color: f32, slope: f32, from: f32) -> Matrix {
    [[0.0, 0.0, 0.0, RED * slope], [0.0, 0.0, 0.0, GREEN * slope], [0.0, 0.0, 0.0, BLUE * slope], [0.0; 4], [color, color, color, from]]
}

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct ColorMatrix {
    matrix: Matrix,
}
impl IGraphicsEffectSource_Impl for ColorMatrix_Impl {}
impl IGraphicsEffect_Impl for ColorMatrix_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok("Matrix".into())
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}
impl IGraphicsEffectD2D1Interop_Impl for ColorMatrix_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(COLOR_MATRIX)
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(3)
    }
    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingleArray(self.matrix.as_flattened())?.cast(),
            // D2D1_COLORMATRIX_ALPHA_MODE_PREMULTIPLIED: what goes out is ready to be laid over the rest
            1 => PropertyValue::CreateUInt32(1)?.cast(),
            2 => PropertyValue::CreateBoolean(true)?.cast(),
            _ => Err(E_BOUNDS.into()),
        }
    }
    fn GetSource(&self, _: u32) -> Result<IGraphicsEffectSource> {
        CompositionEffectSourceParameter::Create(&"behind".into())?.cast()
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

/// What is behind the window, blurred by Windows, through a matrix.
pub fn behind(comp: &Compositor, matrix: Matrix) -> Result<CompositionBrush> {
    let effect: IGraphicsEffect = ColorMatrix { matrix }.into();
    let brush = comp.CreateEffectFactory(&effect)?.CreateBrush()?;
    brush.SetSourceParameter(&"behind".into(), &comp.CreateHostBackdropBrush()?)?;
    brush.cast()
}
