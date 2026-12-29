//! Прозоре вікно на весь монітор, крізь яке проходять кліки. Малий кадр збільшує відеокарта (DirectComposition).
use std::{mem::size_of, ptr::null};
use windows::{core::{Interface, Result}, Win32::{Foundation::{HMODULE, HWND},
    Graphics::{Direct3D::*, Direct3D11::*, DirectComposition::*, Dxgi::{Common::*, *}}}};
use windows::Foundation::Numerics::Matrix3x2;
use windows_sys::Win32::{System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};

pub struct Overlay { pub hwnd: isize, ctx: ID3D11DeviceContext, swap: IDXGISwapChain1, w: usize, _dcomp: IDCompositionDevice, _target: IDCompositionTarget, _visual: IDCompositionVisual }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

fn device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let mut last = None;
    for kind in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let (mut d, mut c) = (None, None);
        match unsafe { D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED,
            None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c)) } {
            Ok(()) => if let (Some(d), Some(c)) = (d, c) { return Ok((d, c)); },
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(windows::core::Error::empty))
}

impl Overlay {
    /// r: межі монітора; w, h: розмір кадру; p: у скільки разів збільшувати.
    pub fn new(r: [i32; 4], w: usize, h: usize, p: f32) -> Result<Overlay> {
        let hwnd = unsafe {
            let x = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                wide("ChibiSnowLayer").as_ptr(), wide("ChibiSnow").as_ptr(), WS_POPUP, r[0], r[1], r[2] - r[0], r[3] - r[1],
                std::ptr::null_mut(), std::ptr::null_mut(), GetModuleHandleW(null()), null());
            SetLayeredWindowAttributes(x, 0, 255, LWA_ALPHA);
            // Панель завдань не повинна вважати цей шар повноекранною програмою.
            SetPropW(x, wide("NonRudeHWND").as_ptr(), 1 as _);
            x as isize
        };
        let made = (|| unsafe {
            let (dev, ctx) = device()?;
            let dxgi: IDXGIDevice = dev.cast()?;
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 { Width: w as u32, Height: h as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default() };
            let swap = factory.CreateSwapChainForComposition(&dev, &desc, None)?;
            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let target = dcomp.CreateTargetForHwnd(HWND(hwnd as _), true)?;
            let visual = dcomp.CreateVisual()?;
            visual.SetContent(&swap)?;
            visual.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR)?;
            visual.SetTransform2(&Matrix3x2 { M11: p, M12: 0.0, M21: 0.0, M22: p, M31: 0.0, M32: 0.0 })?;
            target.SetRoot(&visual)?;
            dcomp.Commit()?;
            Ok(Overlay { hwnd, ctx, swap, w, _dcomp: dcomp, _target: target, _visual: visual })
        })();
        unsafe { if made.is_err() { DestroyWindow(hwnd as _); } else { ShowWindow(hwnd as _, SW_SHOWNOACTIVATE); } }
        made
    }
    /// Помилка означає, що відеодрайвер перезапустився і шар треба створити наново.
    pub fn show(&self, px: &[u32]) -> Result<()> {
        unsafe {
            let back: ID3D11Texture2D = self.swap.GetBuffer(0)?;
            self.ctx.UpdateSubresource(&back, 0, None, px.as_ptr() as _, (self.w * size_of::<u32>()) as u32, 0);
            self.swap.Present(0, DXGI_PRESENT(0)).ok()
        }
    }
}
impl Drop for Overlay { fn drop(&mut self) { unsafe { DestroyWindow(self.hwnd as _); } } }

/// Справжній шар за межами екрана: створюється, приймає кадри, пропускає кліки.
#[test]
fn layer_presents_offscreen() {
    use windows_sys::Win32::UI::WindowsAndMessaging as wm;
    unsafe {
        let name = wide("ChibiSnowLayer");
        let mut c: WNDCLASSW = std::mem::zeroed();
        c.lpfnWndProc = Some(DefWindowProcW); c.hInstance = GetModuleHandleW(null()); c.lpszClassName = name.as_ptr();
        RegisterClassW(&c);
    }
    let o = Overlay::new([-9000, -9000, -8700, -8800], 100, 67, 3.0).expect("шар");
    for k in 0..5u32 { o.show(&vec![0xff00_0000 | k; 100 * 67]).expect("кадр"); }
    let ex = unsafe { wm::GetWindowLongW(o.hwnd as _, wm::GWL_EXSTYLE) } as u32;
    assert!(ex & WS_EX_TRANSPARENT != 0 && ex & WS_EX_LAYERED != 0 && ex & WS_EX_TOPMOST != 0);
}
