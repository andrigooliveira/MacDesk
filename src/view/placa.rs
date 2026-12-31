//! A janela desenhada pela placa de video. O quadro de um video fica nela o tempo todo: zoom e giro nao custam nada.
use crate::tela::*;
use windows::Graphics::DirectX::Direct3D11::IDirect3DSurface;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::WinRT::Direct3D11::CreateDirect3D11SurfaceFromDXGISurface;
use windows::core::{Interface, Result};
use windows_numerics::Matrix3x2;

pub struct Placa { pub tela: Tela, d3d: ID3D11Device, ctx: ID2D1DeviceContext, troca: IDXGISwapChain1 }
/// Onde o tocador desenha, e a mesma imagem para nos.
pub struct Filme { pub alvo: IDirect3DSurface, pub imagem: ID2D1Bitmap }
impl Placa {
    /// `leve`: pelo motor do proprio Windows, sem a placa. A de verdade ocupa uns 55 MB por janela, e uns 20 nao voltam mais: o driver nunca sai do programa. So quem mostra video ou foto grande precisa dela.
    pub fn nova(h: HWND, w: u32, a: u32, leve: bool) -> Result<Placa> {
        unsafe {
            let criar = |tipo, video: bool| -> Result<ID3D11Device> {
                let mut d = None;
                let bandeiras = D3D11_CREATE_DEVICE_BGRA_SUPPORT | if video { D3D11_CREATE_DEVICE_VIDEO_SUPPORT } else { Default::default() };
                D3D11CreateDevice(None, tipo, HMODULE::default(), bandeiras, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
                d.ok_or_else(|| E_FAIL.into())
            };
            // Sem placa que sirva, o Windows faz as vezes dela.
            let d3d = if leve { criar(D3D_DRIVER_TYPE_WARP, false) } else { criar(D3D_DRIVER_TYPE_HARDWARE, true) }.or_else(|_| criar(D3D_DRIVER_TYPE_HARDWARE, false)).or_else(|_| criar(D3D_DRIVER_TYPE_WARP, false))?;
            // O tocador usa a mesma placa das linhas dele.
            if let Ok(m) = d3d.cast::<ID3D11Multithread>() { let _ = m.SetMultithreadProtected(true); }
            let dxgi: IDXGIDevice = d3d.cast()?;
            let fabrica: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)?;
            let ctx = fabrica.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let f: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let q = DXGI_SWAP_CHAIN_DESC1 { Width: w.max(1), Height: a.max(1), Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_NONE, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_IGNORE, ..Default::default() };
            let troca = f.CreateSwapChainForHwnd(&d3d, h, &q, None, None)?;
            let _ = f.MakeWindowAssociation(h, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES);
            let p = Placa { tela: Tela::de(ctx.cast()?)?, d3d, ctx, troca };
            p.mirar()?;
            Ok(p)
        }
    }
    unsafe fn mirar(&self) -> Result<()> {
        unsafe {
            let s: IDXGISurface = self.troca.GetBuffer(0)?;
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() };
            let b = self.ctx.CreateBitmapFromDxgiSurface(&s, Some(&p))?;
            self.ctx.SetTarget(&b);
            Ok(())
        }
    }
    pub fn medir(&self, w: u32, a: u32) -> Result<()> {
        unsafe {
            self.ctx.SetTarget(None);
            self.troca.ResizeBuffers(0, w.max(1), a.max(1), DXGI_FORMAT_UNKNOWN, Default::default())?;
            self.mirar()
        }
    }
    /// Erro aqui e a placa que sumiu: reiniciou o driver ou trocou de placa.
    pub fn pintar(&self, escala: f32, fundo: Tinta, f: impl FnOnce(&Tela)) -> Result<()> {
        unsafe {
            self.ctx.BeginDraw();
            self.ctx.SetTransform(&Matrix3x2::scale(escala, escala));
            self.ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            self.ctx.Clear(Some(&fundo));
            f(&self.tela);
            self.ctx.EndDraw(None, None)?;
            self.troca.Present(1, Default::default()).ok()
        }
    }
    pub fn filme(&self, w: u32, h: u32) -> Result<Filme> {
        unsafe {
            let q = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, ..Default::default() };
            let mut t = None;
            self.d3d.CreateTexture2D(&q, None, Some(&mut t))?;
            let s: IDXGISurface = t.ok_or(E_FAIL)?.cast()?;
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
            Ok(Filme { alvo: CreateDirect3D11SurfaceFromDXGISurface(&s)?.cast()?, imagem: self.ctx.CreateBitmapFromDxgiSurface(&s, Some(&p))?.cast()? })
        }
    }
}
