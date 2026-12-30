//! Host test: runs the module's text-to-number code on the kit's vectors (`double_text.bin`, `atoi.bin`).
//! Usage: hosttest VECTOR_DIR
#[path = "../../../src/num.rs"]
mod num;
#[path = "../../../src/pow10.rs"]
mod pow10;
#[path = "../../../src/atoi_core.rs"]
mod atoi_core;

fn u32le(b: &[u8], p: &mut usize) -> u32 {
    let v = u32::from_le_bytes(b[*p..*p + 4].try_into().unwrap());
    *p += 4;
    v
}

fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let b = std::fs::read(format!("{dir}/double_text.bin")).unwrap();
    let (mut p, mut n, mut bad) = (0, 0, 0);
    while p < b.len() {
        let l = u32le(&b, &mut p) as usize;
        let s = &b[p..p + l];
        p += l;
        let want = u64::from_le_bytes(b[p..p + 8].try_into().unwrap());
        p += 8;
        let got = num::atof_bits(l as u32, |i| s[i as usize]);
        n += 1;
        if got != want {
            bad += 1;
            if bad <= 10 {
                println!("{:?}: got {got:016x} want {want:016x}", String::from_utf8_lossy(s));
            }
        }
    }
    println!("double_text: {n} records, {bad} differing");
    let b = std::fs::read(format!("{dir}/atoi.bin")).unwrap();
    let (mut p, mut n, mut bad) = (0, 0, 0);
    while p < b.len() {
        let l = u32le(&b, &mut p) as usize;
        let s = &b[p..p + l];
        p += l;
        let want = u32le(&b, &mut p) as i32;
        let got = atoi_core::atoi_at(l as u32, |i| s[i as usize]);
        n += 1;
        if got != want {
            bad += 1;
            if bad <= 10 {
                println!("{:?}: got {got} want {want}", String::from_utf8_lossy(s));
            }
        }
    }
    println!("atoi: {n} records, {bad} differing");
}
