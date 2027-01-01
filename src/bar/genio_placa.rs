//! A lampada desenhada pela placa de video, no ritmo do monitor. Ligada, a placa custa dezenas de MB: so vive perto de um voo.
use crate::files::alheias::h;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::core::{Interface, Result, s, w};

/// O que o desenho precisa saber, na ordem de genio.hlsl.
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct Conta { pub topo: f32, pub base: f32, pub dt: f32, pub vao: f32, pub dl: f32, pub dr: f32, pub x: f32, pub gola: f32, pub curva: f32, pub ox: f32, pub oy: f32, pub largura: f32 }
struct Motor { d: ID3D11Device, c: ID3D11DeviceContext, fab: IDXGIFactory2, comp: IDCompositionDevice, v: ID3D11VertexShader, p: ID3D11PixelShader, conta: ID3D11Buffer, liso: ID3D11SamplerState }
thread_local! { static MOTOR: RefCell<Option<Rc<Motor>>> = const { RefCell::new(None) }; static USADO: Cell<Option<Instant>> = const { Cell::new(None) }; }
fn motor() -> Result<Rc<Motor>> {
    USADO.set(Some(Instant::now()));
    if let Some(m) = MOTOR.with_borrow(|m| m.clone()) { return Ok(m); }
    let m = Rc::new(Motor::novo()?);
    MOTOR.set(Some(m.clone()));
    Ok(m)
}
/// Liga a placa antes da hora: o mouse chegou na dock.
pub fn aquecer() { let _ = motor(); }
pub fn esfriar(ja: bool) { if ja || USADO.get().is_some_and(|q| q.elapsed().as_secs() >= 8) { USADO.set(None); MOTOR.set(None); } }
impl Motor {
    fn novo() -> Result<Motor> {
        unsafe {
            let (mut d, mut c) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED, Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
            let (d, c): (ID3D11Device, ID3D11DeviceContext) = (d.ok_or(E_FAIL)?, c.ok_or(E_FAIL)?);
            let x: IDXGIDevice = d.cast()?;
            if let Ok(x) = d.cast::<IDXGIDevice1>() { let _ = x.SetMaximumFrameLatency(1); }
            let (fab, comp) = (x.GetAdapter()?.GetParent()?, DCompositionCreateDevice(&x)?);
            let (mut v, mut p, mut conta, mut liso) = (None, None, None, None);
            d.CreateVertexShader(include_bytes!("genio_v.cso"), None, Some(&mut v))?;
            d.CreatePixelShader(include_bytes!("genio_p.cso"), None, Some(&mut p))?;
            d.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: size_of::<Conta>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut conta))?;
            d.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, ComparisonFunc: D3D11_COMPARISON_NEVER, MaxLOD: f32::MAX, ..Default::default() }, Some(&mut liso))?;
            Ok(Motor { d, c, fab, comp, v: v.ok_or(E_FAIL)?, p: p.ok_or(E_FAIL)?, conta: conta.ok_or(E_FAIL)?, liso: liso.ok_or(E_FAIL)? })
        }
    }
}
/// Uma janela pintada pela placa.
pub struct Quadro { m: Rc<Motor>, troca: IDXGISwapChain1, foto: ID3D11ShaderResourceView, _alvo: IDCompositionTarget, _visto: IDCompositionVisual, w: u32, a: u32 }
impl Quadro {
    pub fn novo(j: isize, w: u32, a: u32, fw: u32, fa: u32, p: &[u8]) -> Result<Quadro> {
        if p.len() < fw as usize * fa as usize * 4 || fw == 0 || fa == 0 { return Err(E_INVALIDARG.into()); }
        let m = motor()?;
        unsafe {
            let um = DXGI_SAMPLE_DESC { Count: 1, Quality: 0 };
            let (mut t, mut foto) = (None, None);
            m.d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: fw, Height: fa, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: um, Usage: D3D11_USAGE_IMMUTABLE, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, ..Default::default() }, Some(&D3D11_SUBRESOURCE_DATA { pSysMem: p.as_ptr() as *const _, SysMemPitch: fw * 4, SysMemSlicePitch: 0 }), Some(&mut t))?;
            m.d.CreateShaderResourceView(&t.ok_or(E_FAIL)?, None, Some(&mut foto))?;
            let troca = m.fab.CreateSwapChainForComposition(&m.d, &DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: a, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: um, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default() }, None)?;
            let (alvo, visto) = (m.comp.CreateTargetForHwnd(h(j), true)?, m.comp.CreateVisual()?);
            visto.SetContent(&troca)?;
            alvo.SetRoot(&visto)?;
            m.comp.Commit()?;
            Ok(Quadro { troca, foto: foto.ok_or(E_FAIL)?, _alvo: alvo, _visto: visto, w, a, m })
        }
    }
    fn desenhar(&self, k: &Conta) -> Result<ID3D11Texture2D> {
        unsafe {
            let (m, t) = (&self.m, self.troca.GetBuffer::<ID3D11Texture2D>(0)?);
            let mut r = None;
            m.d.CreateRenderTargetView(&t, None, Some(&mut r))?;
            m.c.UpdateSubresource(&m.conta, 0, None, k as *const _ as *const _, 0, 0);
            m.c.OMSetRenderTargets(Some(&[r]), None);
            m.c.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: self.w as f32, Height: self.a as f32, MaxDepth: 1.0, ..Default::default() }]));
            m.c.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            m.c.VSSetShader(&m.v, None);
            m.c.PSSetShader(&m.p, None);
            m.c.PSSetConstantBuffers(0, Some(&[Some(m.conta.clone())]));
            m.c.PSSetShaderResources(0, Some(&[Some(self.foto.clone())]));
            m.c.PSSetSamplers(0, Some(&[Some(m.liso.clone())]));
            m.c.Draw(3, 0);
            m.c.OMSetRenderTargets(None, None);
            Ok(t)
        }
    }
    pub fn pintar(&self, k: &Conta) -> Result<()> { self.desenhar(k)?; unsafe { self.troca.Present(0, DXGI_PRESENT(0)).ok() } }
    /// Os pontos que a placa desenhou.
    #[cfg(test)] pub fn ler(&self, k: &Conta) -> Result<Vec<u8>> {
        unsafe {
            let t = self.desenhar(k)?;
            let mut q = None;
            self.m.d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: self.w, Height: self.a, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..Default::default() }, None, Some(&mut q))?;
            let q = q.ok_or(E_FAIL)?;
            self.m.c.CopyResource(&q, &t);
            let mut x = D3D11_MAPPED_SUBRESOURCE::default();
            self.m.c.Map(&q, 0, D3D11_MAP_READ, 0, Some(&mut x))?;
            let v = (0..self.a as usize).flat_map(|y| std::slice::from_raw_parts((x.pData as *const u8).add(y * x.RowPitch as usize), self.w as usize * 4).to_vec()).collect();
            self.m.c.Unmap(&q, 0);
            Ok(v)
        }
    }
}
/// Espera o proximo quadro do monitor mais rapido. O DwmFlush pode seguir o mais lento.
pub fn ritmo() {
    type Espera = unsafe extern "system" fn(u32, *const isize, u32) -> u32;
    static F: std::sync::OnceLock<Option<Espera>> = std::sync::OnceLock::new();
    let f = F.get_or_init(|| unsafe { let m = GetModuleHandleW(w!("dcomp.dll")).or_else(|_| LoadLibraryExW(w!("dcomp.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)).ok()?; GetProcAddress(m, s!("DCompositionWaitForCompositorClock")).map(|p| std::mem::transmute::<_, Espera>(p)) });
    unsafe { if f.is_none_or(|f| f(0, std::ptr::null(), 50) != 0) { let _ = windows::Win32::Graphics::Dwm::DwmFlush(); } }
}

#[cfg(test)]
mod testes {
    /// `cargo test compila_o_desenho -- --ignored` depois de mudar genio.hlsl.
    #[test] #[ignore] fn compila_o_desenho() {
        use std::ffi::c_void;
        windows_core::link!("d3dcompiler_47.dll" "system" fn D3DCompile(p: *const u8, n: usize, nome: *const u8, d: *const c_void, i: *const c_void, entra: *const u8, alvo: *const u8, f1: u32, f2: u32, sai: *mut *mut c_void, erro: *mut *mut c_void) -> i32);
        use windows::{Win32::Graphics::Direct3D::ID3DBlob, core::Interface};
        let t = std::fs::read("src/bar/genio.hlsl").unwrap();
        for (e, a, f) in [(c"v", c"vs_5_0", "src/bar/genio_v.cso"), (c"p", c"ps_5_0", "src/bar/genio_p.cso")] { unsafe {
            let (mut s, mut x) = (std::ptr::null_mut(), std::ptr::null_mut());
            let r = D3DCompile(t.as_ptr(), t.len(), std::ptr::null(), std::ptr::null(), std::ptr::null(), e.as_ptr() as _, a.as_ptr() as _, 1 << 15, 0, &mut s, &mut x);
            let ler = |p: *mut c_void| { let b = ID3DBlob::from_raw(p); std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec() };
            assert!(r >= 0, "{}", if x.is_null() { String::new() } else { String::from_utf8_lossy(&ler(x)).into() });
            std::fs::write(f, ler(s)).unwrap();
        } }
    }
}
