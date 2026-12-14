struct Uniformes {
    inv_view_proj: mat4x4<f32>,
    camera: vec4<f32>,
    fundo: vec4<f32>,   // linear
    linha: vec4<f32>,   // linear; a = intensidade máxima
};

@group(0) @binding(0) var<uniform> u: Uniformes;

struct Saida {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

// Triângulo que cobre a tela toda, sem buffer de vértices.
@vertex
fn vs(@builtin(vertex_index) i: u32) -> Saida {
    let xy = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    var s: Saida;
    s.pos = vec4<f32>(xy, 0.0, 1.0);
    s.ndc = xy;
    return s;
}

fn desprojetar(ndc: vec2<f32>, z: f32) -> vec3<f32> {
    let p = u.inv_view_proj * vec4<f32>(ndc, z, 1.0);
    return p.xyz / p.w;
}

@fragment
fn fs(e: Saida) -> @location(0) vec4<f32> {
    // Z invertido: 1 = plano próximo.
    let perto = desprojetar(e.ndc, 1.0);
    let meio = desprojetar(e.ndc, 0.5);
    let dir = normalize(meio - perto);
    if (abs(dir.y) < 1e-6) {
        return u.fundo;
    }
    let t = -perto.y / dir.y;
    if (t <= 0.0) {
        return u.fundo;
    }
    let p = perto + dir * t;
    let c = p.xz;
    let largura = fwidth(c);
    let g = abs(fract(c - 0.5) - 0.5) / max(largura, vec2<f32>(1e-5));
    var cor = u.linha.rgb;
    var a = 1.0 - min(min(g.x, g.y), 1.0);
    // Eixos: X em vermelho (linha z = 0), Z em azul (linha x = 0).
    let eixo_x = 1.0 - min(abs(c.y) / max(largura.y * 1.5, 1e-5), 1.0);
    let eixo_z = 1.0 - min(abs(c.x) / max(largura.x * 1.5, 1e-5), 1.0);
    if (eixo_x > 0.0) {
        cor = vec3<f32>(0.85, 0.03, 0.03);
        a = max(a, eixo_x);
    } else if (eixo_z > 0.0) {
        cor = vec3<f32>(0.05, 0.15, 0.9);
        a = max(a, eixo_z);
    }
    let dist = length(p - u.camera.xyz);
    a = a * u.linha.a * clamp(1.0 - dist / 60.0, 0.0, 1.0);
    return vec4<f32>(mix(u.fundo.rgb, cor, a), 1.0);
}
