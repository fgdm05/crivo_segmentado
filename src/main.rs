use std::{thread};
use bitvec::prelude::*;
use std::env;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;

const BITS: usize = usize::BITS as usize;

const BLOCO_BYTES: usize = 32 * 1024;
const BLOCO_PALAVRAS: usize = BLOCO_BYTES / std::mem::size_of::<usize>();

fn validar_entrada(args: &Vec<String>) -> Result<(u64, usize), String> {

    if args.len() < 3 {
        return Err(String::from("prog <expoente> <threads>"));
    }

    let arg_thrds: usize = match args[2].parse() {
        Ok(t) if t >= 1 => t,
        _ => {
            return Err(String::from("threads deve ser um inteiro >= 1"));
        }
    };

    if let Ok(count) = thread::available_parallelism() {
        assert!(count.get() >= 1_usize);
        println!("{count} threads disponíveis");
        println!("{arg_thrds} selecionadas");
    }

    let parse : u64 = match args[1].parse() {
        Ok(t) if 1 <= t && t <= 32 => t,
        _ => {
            return Err(String::from("Valor de cálculo limitado, use um valor entre 1 até 32"));
        }
    };

    Ok((parse, arg_thrds))
}

fn imprimir(crivo: &BitVec<usize, Lsb0>) {
    println!();
    for(i, bit) in crivo.iter().enumerate() {
        if *bit {
            let a = if i == 0 { 2 } else {2*i+1};
            println!("{a}");
        }
    }
    println!();
}

fn primos_1t(crivo: &mut BitVec<usize, Lsb0>, n: usize) -> Result<(), String> {

    let limite = (n as f64).sqrt() as usize;

    for i in 1..=limite/2 {
        if crivo[i] {
            let p = 2*i+1;
            for j in (p*p..=n).step_by(2*p) {
                let idx = (j - 1)/2;
                crivo.set(idx, false);
            }     
        }
    }

    Ok(())
}

fn primeiro_idx(idx: usize, p: usize) -> usize {
    let valor = 2 * idx + 1;
    let mut m = ((valor + p - 1) / p) * p;
    m = m.max(p * p);
    if m % 2 == 0 { m += p; }
    (m - 1) / 2
}

fn calcular_crivo(
    bloco: &mut BitSlice<usize, Lsb0>,
    idx_inicio: usize,
    primos_base: &[usize],
    idx_max: usize,
) {
    let idx_fim = (idx_inicio + bloco.len() - 1).min(idx_max);

    for &primo in primos_base {
        let k = primeiro_idx(idx_inicio, primo);
        for j in (k..=idx_fim).step_by(primo) {
            bloco.set(j - idx_inicio, false);
        }
    }
}

fn primos_nt(crivo: &mut BitVec<usize, Lsb0>, n: usize, n_threads: usize) -> Result<(), String> {

    if n_threads <= 0 {
        return Err(String::from("Quantidade de threads inválida!"));
    }

    if n_threads == 1 {
        return primos_1t(crivo, n);
    }

    let limite = (n as f64).sqrt() as usize;

    primos_1t(crivo, limite)?;

    let primos_base: Vec<usize> = (1..=limite/2)
                                    .filter(|&i| crivo[i] && 2*i + 1 <= limite)
                                    .map(|i| 2*i+1).collect();

    let idx_max = (n - 1) / 2;
    let palavra_ini = (limite / 2 + 1) / BITS;
    let restantes = &mut crivo.as_raw_mut_slice()[palavra_ini..];
    
    let total_palavras = restantes.len();
    let total_blocos = total_palavras.div_ceil(BLOCO_PALAVRAS);
    let proximo_bloco = AtomicUsize::new(0);
    let base_addr = restantes.as_mut_ptr() as usize;

    let contador = &proximo_bloco;
    let base = &primos_base;
 
    thread::scope(|s| {
        for _ in 0..n_threads {
            s.spawn(move || loop {
                let k = contador.fetch_add(1, Ordering::Relaxed);
                if k >= total_blocos { break; }

                let inicio = k * BLOCO_PALAVRAS;
                let qtd = BLOCO_PALAVRAS.min(total_palavras - inicio);
                let chunk = unsafe {
                    std::slice::from_raw_parts_mut((base_addr as *mut usize).add(inicio), qtd)
                };
                
                let idx_inicio = (palavra_ini + k * BLOCO_PALAVRAS) * BITS;
                let bloco = BitSlice::<usize, Lsb0>::from_slice_mut(chunk);
                calcular_crivo(bloco, idx_inicio, base, idx_max);
            });
        }
    });

    Ok(())
}

fn main() {

    let args: Vec<String> = env::args().collect();

    let (parse, arg_threads) = match validar_entrada(&args) {
        Ok(x) => x,
        Err(s) => {
            eprintln!("{s}");
            return;
        }
    };
    
    let n = (2_u64.pow(parse.try_into().unwrap()) - 1) as usize;
    let mut crivo = bitvec![usize, Lsb0; 1; n/2 + 1];
    //    [2=true, numeros impares] => estrutura do bitvec!
    // p:  2  3  5  7  9  11 13
    // i: [0][1][2][3][4][5][6]
    // p = 2 * i + 1
    // p = 2 <=> i = 0

    if arg_threads == 1 {
        primos_1t(&mut crivo, n);

    } else {
        match primos_nt(&mut crivo, n, arg_threads) {
            Err(s) => {
                eprintln!("{s}");
                return;
            }
            _ => {}
        }
    }

    // imprimir(&crivo);

}

#[cfg(test)]
mod tests {
    use super::*;

    fn crivo_1t(n: usize) -> BitVec<usize, Lsb0> {
        let mut c = bitvec![usize, Lsb0; 1; n / 2 + 1];
        primos_1t(&mut c, n);
        c
    }

    fn crivo_nt(n: usize, threads: usize) -> BitVec<usize, Lsb0> {
        let mut c = bitvec![usize, Lsb0; 1; n / 2 + 1];
        primos_nt(&mut c, n, threads);
        c
    }

    #[test]
    fn nt_igual_a_1t() {
        for n in [15, 63, 100 - 1, 1023, 4095, 65_535, 1_048_575] {
            let referencia = crivo_1t(n);
            for threads in [1, 2, 3, 4, 7, 8, 16] {
                assert_eq!(
                    crivo_nt(n, threads),
                    referencia,
                    "divergiu com n={n}, threads={threads}"
                );
            }
        }
    }
}
