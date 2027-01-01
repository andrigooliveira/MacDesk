// A mesma conta de Pintor::pintar, feita na placa. Compilado pelo teste `compila_o_desenho` para genio_v.cso e genio_p.cso.
cbuffer C : register(b0) { float topo, base, dt, vao; float dl, dr, x, gola; float curva, ox, oy, largura; };
Texture2D foto : register(t0);
SamplerState liso : register(s0);
float4 v(uint i : SV_VertexID) : SV_Position { return float4(i == 1 ? 3 : -1, i == 2 ? -3 : 1, 0, 1); }
float4 p(float4 em : SV_Position) : SV_Target {
    float y = em.y + oy, px = em.x + ox;
    float aperto = smoothstep(0, 1, (y - dt) / vao) * curva;
    float e = lerp(dl, x - gola / 2, aperto), d = lerp(dr, x + gola / 2, aperto);
    // As pontas entram so em parte, para a curva nao ficar em degraus.
    float cobre = saturate(px - e + 0.5) * saturate(d - px + 0.5);
    if (y < topo || y >= base || cobre <= 0) return 0;
    float h = (y - topo) / (base - topo), cada = 1 / (d - e), u = (px - e) * cada;
    // Apertada, cada ponto da tela junta varios da imagem.
    int n = clamp((int)ceil(largura * cada / 2 - 0.01), 1, 64);
    float4 s = 0;
    for (int i = 0; i < n; i++) s += foto.SampleLevel(liso, float2(u + ((i + 0.5) / n - 0.5) * (n > 1 ? cada : 0), h), 0);
    return s / n * cobre;
}
