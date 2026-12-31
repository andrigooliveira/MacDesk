//! A placa de video para capturar: recorta um quadro nela mesma e, quando preciso, le os pontos.
use std::sync::Mutex;
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::Direct3D11::*;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::WinRT::Direct3D11::*;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::{Interface, Result, factory};

pub struct Grafica { d: ID3D11Device, c: ID3D11DeviceContext, pub rt: IDirect3DDevice, leitura: Mutex<Option<(u32, u32, ID3D11Texture2D)>> }
unsafe impl Send for Grafica {}
unsafe impl Sync for Grafica {}
impl Grafica {
    pub fn nova() -> Result<Grafica> { Grafica::criar(false) }
    /// O motor do proprio Windows, sem a placa: ocupa 1 MB, contra uns 50.
    pub fn leve() -> Result<Grafica> { Grafica::criar(true) }
    /// Numa placa certa: a que tem o monitor.
    pub fn da_placa(p: &IDXGIAdapter1) -> Result<Grafica> {
        unsafe {
            let criar = |video: bool| -> Result<(ID3D11Device, ID3D11DeviceContext)> { let (mut d, mut c) = (None, None); D3D11CreateDevice(&p.cast::<IDXGIAdapter>()?, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | if video { D3D11_CREATE_DEVICE_VIDEO_SUPPORT } else { Default::default() }, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?; Ok((d.ok_or(E_FAIL)?, c.ok_or(E_FAIL)?)) };
            let (d, c) = criar(true).or_else(|_| criar(false))?;
            Grafica::com(d, c)
        }
    }
    fn com(d: ID3D11Device, c: ID3D11DeviceContext) -> Result<Grafica> {
        unsafe {
            // O codificador usa a mesma placa em outra linha.
            if let Ok(m) = d.cast::<ID3D11Multithread>() { let _ = m.SetMultithreadProtected(true); }
            let rt = CreateDirect3D11DeviceFromDXGIDevice(&d.cast::<IDXGIDevice>()?)?.cast()?;
            Ok(Grafica { d, c, rt, leitura: Mutex::new(None) })
        }
    }
    pub fn aparelho(&self) -> ID3D11Device { self.d.clone() }
    pub fn placa(&self) -> Result<IDXGIDevice> { self.d.cast() }
    pub fn copiar_tudo(&self, para: &ID3D11Texture2D, de: &ID3D11Texture2D) { unsafe { self.c.CopyResource(para, de); } }
    pub fn superficie(t: &ID3D11Texture2D) -> Result<IDirect3DSurface> { unsafe { CreateDirect3D11SurfaceFromDXGISurface(&t.cast::<IDXGISurface>()?)?.cast() } }
    fn criar(leve: bool) -> Result<Grafica> {
        unsafe {
            let criar = |tipo, video: bool| -> Result<(ID3D11Device, ID3D11DeviceContext)> {
                let (mut d, mut c) = (None, None);
                D3D11CreateDevice(None, tipo, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | if video { D3D11_CREATE_DEVICE_VIDEO_SUPPORT } else { Default::default() }, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
                Ok((d.ok_or(E_FAIL)?, c.ok_or(E_FAIL)?))
            };
            let (d, c) = if leve { criar(D3D_DRIVER_TYPE_WARP, false) } else { criar(D3D_DRIVER_TYPE_HARDWARE, true) }.or_else(|_| criar(D3D_DRIVER_TYPE_HARDWARE, false)).or_else(|_| criar(D3D_DRIVER_TYPE_WARP, false))?;
            Grafica::com(d, c)
        }
    }
    pub fn textura(&self, w: u32, h: u32, le: bool) -> Result<ID3D11Texture2D> {
        let q = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: if le { D3D11_USAGE_STAGING } else { D3D11_USAGE_DEFAULT }, BindFlags: if le { 0 } else { (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32 }, CPUAccessFlags: if le { D3D11_CPU_ACCESS_READ.0 as u32 } else { 0 }, ..Default::default() };
        let mut t = None;
        unsafe { self.d.CreateTexture2D(&q, None, Some(&mut t))?; }
        Ok(t.ok_or(E_FAIL)?)
    }
    fn dentro(s: &IDirect3DSurface) -> Result<ID3D11Texture2D> { unsafe { s.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface() } }
    fn copiar(&self, para: &ID3D11Texture2D, de: &ID3D11Texture2D, x: u32, y: u32, w: u32, h: u32) { unsafe { self.c.CopySubresourceRegion(para, 0, 0, 0, 0, de, 0, Some(&D3D11_BOX { left: x, top: y, front: 0, right: x + w, bottom: y + h, back: 1 })); } }
    /// Uma copia so do pedaco, pronta para o codificador.
    pub fn recortar(&self, s: &IDirect3DSurface, x: u32, y: u32, w: u32, h: u32) -> Result<IDirect3DSurface> {
        let t = self.textura(w, h, false)?;
        self.copiar(&t, &Self::dentro(s)?, x, y, w, h);
        Self::superficie(&t)
    }
    /// Os pontos de cima, em BGRA.
    pub fn ler(&self, s: &IDirect3DSurface, w: u32, h: u32) -> Result<Vec<u8>> {
        let mut g = self.leitura.lock().unwrap();
        if g.as_ref().is_none_or(|g| (g.0, g.1) != (w, h)) { *g = Some((w, h, self.textura(w, h, true)?)); }
        let t = &g.as_ref().unwrap().2;
        self.copiar(t, &Self::dentro(s)?, 0, 0, w, h);
        unsafe {
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.c.Map(t, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let mut p = Vec::with_capacity(w as usize * h as usize * 4);
            for y in 0..h as usize { p.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w as usize * 4)); }
            self.c.Unmap(t, 0);
            Ok(p)
        }
    }
}

/// O Windows entregando os quadros de uma janela ou de um monitor.
pub struct Olho { fila: Direct3D11CaptureFramePool, sessao: GraphicsCaptureSession, pub tamanho: SizeInt32 }
impl Drop for Olho { fn drop(&mut self) { let _ = self.sessao.Close(); let _ = self.fila.Close(); } }
impl Olho {
    pub fn janela(g: &Grafica, h: isize) -> Result<Olho> { unsafe { Olho::abrir(g, factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(HWND(h as *mut _))?, false) } }
    pub fn monitor(g: &Grafica, m: isize, cursor: bool) -> Result<Olho> { unsafe { Olho::abrir(g, factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(HMONITOR(m as *mut _))?, cursor) } }
    fn abrir(g: &Grafica, item: GraphicsCaptureItem, cursor: bool) -> Result<Olho> {
        let tamanho = item.Size()?;
        let fila = Direct3D11CaptureFramePool::CreateFreeThreaded(&g.rt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, tamanho)?;
        let sessao = fila.CreateCaptureSession(&item)?;
        let _ = sessao.SetIsCursorCaptureEnabled(cursor);
        // A borda amarela so sai no Windows 11.
        let _ = sessao.SetIsBorderRequired(false);
        sessao.StartCapture()?;
        Ok(Olho { fila, sessao, tamanho })
    }
    pub fn proximo(&self) -> Option<Direct3D11CaptureFrame> { self.fila.TryGetNextFrame().ok() }
    /// O que e capturado mudou de tamanho, ou e preciso um quadro novo.
    pub fn renovar(&self, g: &Grafica) { let _ = self.fila.Recreate(&g.rt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, self.tamanho); }
    /// O quadro mais novo, se a tela mudou.
    pub fn quadro(&self) -> Option<Direct3D11CaptureFrame> { let mut u: Option<Direct3D11CaptureFrame> = None; while let Ok(f) = self.fila.TryGetNextFrame() { if let Some(v) = u.replace(f) { let _ = v.Close(); } } u }
}
