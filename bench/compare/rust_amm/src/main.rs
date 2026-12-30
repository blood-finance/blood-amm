use std::collections::HashMap;
use std::hint::black_box;
use std::time::Instant;

// Exact 4x64-bit U256 / 8x64-bit U512 with Knuth Algorithm D (identical algorithm to blood_u256).

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
struct U256([u64; 4]);

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
struct U512([u64; 8]);

const ZERO: U256 = U256([0, 0, 0, 0]);
const ONE: U256 = U256([1, 0, 0, 0]);
const MAX_U256: U256 = U256([u64::MAX, u64::MAX, u64::MAX, u64::MAX]);
const Q96: U256 = U256([0, 0x1_0000_0000, 0, 0]);
const Q128: U256 = U256([0, 0, 1, 0]);
const MAX_U160: U256 = U256([u64::MAX, u64::MAX, 0xFFFF_FFFF, 0]);

const MIN_TICK: i32 = -887_272;
const MAX_TICK: i32 = 887_272;
const MIN_SQRT_RATIO: U256 = U256([4_295_128_739, 0, 0, 0]);

impl U256 {
    #[inline]
    fn from_u64(v: u64) -> Self {
        U256([v, 0, 0, 0])
    }

    fn from_dec(s: &str) -> Self {
        let mut acc = ZERO;
        for b in s.bytes() {
            let d = (b - b'0') as u64;
            acc = acc.mul_u64(10).wrapping_add(U256::from_u64(d));
        }
        acc
    }

    fn to_dec(self) -> String {
        if self.is_zero() {
            return "0".to_string();
        }
        let mut cur = self;
        let mut rev = Vec::new();
        while !cur.is_zero() {
            let (q, rem) = cur.div_rem_u64(1_000_000_000_000_000_000);
            let mut chunk = rem;
            if !q.is_zero() {
                for _ in 0..18 {
                    rev.push(b'0' + (chunk % 10) as u8);
                    chunk /= 10;
                }
            } else {
                while chunk > 0 {
                    rev.push(b'0' + (chunk % 10) as u8);
                    chunk /= 10;
                }
            }
            cur = q;
        }
        rev.reverse();
        String::from_utf8(rev).unwrap()
    }

    #[inline]
    fn is_zero(self) -> bool {
        (self.0[0] | self.0[1] | self.0[2] | self.0[3]) == 0
    }

    #[inline]
    fn is_negative_i256(self) -> bool {
        (self.0[3] >> 63) != 0
    }

    #[inline]
    fn cmp_u(self, other: Self) -> std::cmp::Ordering {
        for i in (0..4).rev() {
            if self.0[i] != other.0[i] {
                return self.0[i].cmp(&other.0[i]);
            }
        }
        std::cmp::Ordering::Equal
    }

    #[inline]
    fn bit_len(self) -> u64 {
        if self.0[3] != 0 { return 256 - self.0[3].leading_zeros() as u64; }
        if self.0[2] != 0 { return 192 - self.0[2].leading_zeros() as u64; }
        if self.0[1] != 0 { return 128 - self.0[1].leading_zeros() as u64; }
        if self.0[0] != 0 { return 64 - self.0[0].leading_zeros() as u64; }
        0
    }

    #[inline]
    fn overflowing_add(self, rhs: Self) -> (Self, bool) {
        let mut out = [0u64; 4];
        let mut carry = 0u128;
        for i in 0..4 {
            let s = self.0[i] as u128 + rhs.0[i] as u128 + carry;
            out[i] = s as u64;
            carry = s >> 64;
        }
        (U256(out), carry != 0)
    }

    #[inline]
    fn wrapping_add(self, rhs: Self) -> Self {
        self.overflowing_add(rhs).0
    }

    #[inline]
    fn overflowing_sub(self, rhs: Self) -> (Self, bool) {
        let mut out = [0u64; 4];
        let mut borrow = 0u64;
        for i in 0..4 {
            let (d1, b1) = self.0[i].overflowing_sub(rhs.0[i]);
            let (d2, b2) = d1.overflowing_sub(borrow);
            out[i] = d2;
            borrow = (b1 as u64) + (b2 as u64);
        }
        (U256(out), borrow != 0)
    }

    #[inline]
    fn wrapping_sub(self, rhs: Self) -> Self {
        self.overflowing_sub(rhs).0
    }

    #[inline]
    fn mul_u64(self, m: u64) -> Self {
        let mut out = [0u64; 4];
        let mut carry = 0u128;
        for i in 0..4 {
            let p = (self.0[i] as u128) * (m as u128) + carry;
            out[i] = p as u64;
            carry = p >> 64;
        }
        U256(out)
    }

    #[inline]
    fn widening_mul(self, rhs: Self) -> U512 {
        let mut r = [0u64; 8];
        for i in 0..4 {
            let mut carry = 0u128;
            for j in 0..4 {
                let prod = (self.0[i] as u128) * (rhs.0[j] as u128) + (r[i + j] as u128) + carry;
                r[i + j] = prod as u64;
                carry = prod >> 64;
            }
            r[i + 4] = carry as u64;
        }
        U512(r)
    }

    #[inline]
    fn wrapping_mul(self, rhs: Self) -> Self {
        let w = self.widening_mul(rhs);
        U256([w.0[0], w.0[1], w.0[2], w.0[3]])
    }

    #[inline]
    fn shl(self, s: u64) -> Self {
        if s >= 256 { return ZERO; }
        if s == 0 { return self; }
        let words = (s / 64) as usize;
        let bits = s % 64;
        let mut out = [0u64; 4];
        if bits == 0 {
            for i in words..4 { out[i] = self.0[i - words]; }
        } else {
            let inv = 64 - bits;
            for i in words..4 {
                let hi = self.0[i - words] << bits;
                let lo = if i > words { self.0[i - words - 1] >> inv } else { 0 };
                out[i] = hi | lo;
            }
        }
        U256(out)
    }

    #[inline]
    fn shr(self, s: u64) -> Self {
        if s >= 256 { return ZERO; }
        if s == 0 { return self; }
        let words = (s / 64) as usize;
        let bits = s % 64;
        let mut out = [0u64; 4];
        let limit = 4 - words;
        if bits == 0 {
            for i in 0..limit { out[i] = self.0[i + words]; }
        } else {
            let inv = 64 - bits;
            for i in 0..limit {
                let lo = self.0[i + words] >> bits;
                let hi = if i + words + 1 < 4 { self.0[i + words + 1] << inv } else { 0 };
                out[i] = lo | hi;
            }
        }
        U256(out)
    }

    #[inline]
    fn sar(self, s: u64) -> Self {
        let neg = self.is_negative_i256();
        let fill = if neg { u64::MAX } else { 0 };
        if s >= 256 { return U256([fill; 4]); }
        if s == 0 { return self; }
        let words = (s / 64) as usize;
        let bits = s % 64;
        let mut out = [fill; 4];
        let limit = 4 - words;
        if bits == 0 {
            for i in 0..limit { out[i] = self.0[i + words]; }
        } else {
            let inv = 64 - bits;
            for i in 0..limit {
                let lo = self.0[i + words] >> bits;
                let hi = if i + words + 1 < 4 { self.0[i + words + 1] << inv } else { fill << inv };
                out[i] = lo | hi;
            }
        }
        U256(out)
    }

    #[inline]
    fn div_rem_u64(self, d: u64) -> (Self, u64) {
        let mut q = [0u64; 4];
        let mut rem = 0u128;
        for i in (0..4).rev() {
            let num = (rem << 64) | (self.0[i] as u128);
            q[i] = (num / d as u128) as u64;
            rem = num % d as u128;
        }
        (U256(q), rem as u64)
    }

    fn limb_len(self) -> usize {
        for i in (0..4).rev() {
            if self.0[i] != 0 { return i + 1; }
        }
        0
    }

    fn div_rem(self, b: Self) -> (Self, Self) {
        if self.cmp_u(b) == std::cmp::Ordering::Less {
            return (ZERO, self);
        }
        let n = b.limb_len();
        if n == 1 {
            let (q, r) = self.div_rem_u64(b.0[0]);
            return (q, U256::from_u64(r));
        }
        let u = [self.0[0], self.0[1], self.0[2], self.0[3], 0, 0, 0, 0];
        let (q, rem) = knuth_div_rem(u, self.limb_len(), b.0, n);
        (U256([q[0], q[1], q[2], q[3]]), U256(rem))
    }
}

fn knuth_div_rem(u: [u64; 8], u_len: usize, v: [u64; 4], n: usize) -> ([u64; 8], [u64; 4]) {
    let shift = v[n - 1].leading_zeros();
    let mut vn = [0u64; 4];
    let mut un = [0u64; 9];
    if shift == 0 {
        vn[..n].copy_from_slice(&v[..n]);
        un[..u_len].copy_from_slice(&u[..u_len]);
    } else {
        let inv = 64 - shift;
        for vi in (1..n).rev() {
            vn[vi] = (v[vi] << shift) | (v[vi - 1] >> inv);
        }
        vn[0] = v[0] << shift;
        un[u_len] = u[u_len - 1] >> inv;
        for ui in (1..u_len).rev() {
            un[ui] = (u[ui] << shift) | (u[ui - 1] >> inv);
        }
        un[0] = u[0] << shift;
    }

    let mut q = [0u64; 8];
    let v1 = vn[n - 1] as u128;
    let v0 = vn[n - 2] as u128;
    let m = u_len - n;
    for step in 0..=m {
        let j = m - step;
        let num = ((un[j + n] as u128) << 64) | (un[j + n - 1] as u128);
        let mut q_hat = if (un[j + n] as u128) >= v1 { u64::MAX as u128 } else { num / v1 };
        let mut r_hat = if (un[j + n] as u128) >= v1 {
            (un[j + n - 1] as u128) + v1
        } else {
            num % v1
        };
        let u_next = un[j + n - 2] as u128;
        while r_hat < (1u128 << 64) && q_hat * v0 > (r_hat << 64) + u_next {
            q_hat -= 1;
            r_hat += v1;
        }

        let mut mul_carry = 0u128;
        let mut sub_borrow = false;
        for i in 0..n {
            let p = q_hat * (vn[i] as u128) + mul_carry;
            mul_carry = p >> 64;
            let (d1, b1) = un[j + i].overflowing_sub(p as u64);
            let (d2, b2) = d1.overflowing_sub(sub_borrow as u64);
            un[j + i] = d2;
            sub_borrow = b1 || b2;
        }
        let (d1, b1) = un[j + n].overflowing_sub(mul_carry as u64);
        let (d2, b2) = d1.overflowing_sub(sub_borrow as u64);
        un[j + n] = d2;
        if b1 || b2 {
            q_hat -= 1;
            let mut carry = false;
            for i in 0..n {
                let (s1, c1) = un[j + i].overflowing_add(vn[i]);
                let (s2, c2) = s1.overflowing_add(carry as u64);
                un[j + i] = s2;
                carry = c1 || c2;
            }
            un[j + n] = un[j + n].wrapping_add(carry as u64);
        }
        q[j] = q_hat as u64;
    }

    let mut rem = [0u64; 4];
    if shift == 0 {
        rem[..n].copy_from_slice(&un[..n]);
    } else {
        let inv = 64 - shift;
        for i in 0..(n - 1) {
            rem[i] = (un[i] >> shift) | (un[i + 1] << inv);
        }
        rem[n - 1] = un[n - 1] >> shift;
    }
    (q, rem)
}

fn u512_div_rem_u256(a: U512, m: U256) -> (U512, U256) {
    let mut u_len = 0;
    for i in (0..8).rev() {
        if a.0[i] != 0 { u_len = i + 1; break; }
    }
    let n = m.limb_len();
    if u_len < n {
        return (U512([0; 8]), U256([a.0[0], a.0[1], a.0[2], a.0[3]]));
    }
    if n == 1 {
        let d = m.0[0] as u128;
        let mut q = [0u64; 8];
        let mut rem = 0u128;
        for i in (0..8).rev() {
            let num = (rem << 64) | (a.0[i] as u128);
            q[i] = (num / d) as u64;
            rem = num % d;
        }
        return (U512(q), U256::from_u64(rem as u64));
    }
    let (q, rem) = knuth_div_rem(a.0, u_len, m.0, n);
    (U512(q), U256(rem))
}

#[inline]
fn mul_div(a: U256, b: U256, denom: U256) -> U256 {
    if a.is_zero() || b.is_zero() { return ZERO; }
    let (q, _) = u512_div_rem_u256(a.widening_mul(b), denom);
    U256([q.0[0], q.0[1], q.0[2], q.0[3]])
}

#[inline]
fn mul_div_up(a: U256, b: U256, denom: U256) -> U256 {
    if a.is_zero() || b.is_zero() { return ZERO; }
    let (q, r) = u512_div_rem_u256(a.widening_mul(b), denom);
    let res = U256([q.0[0], q.0[1], q.0[2], q.0[3]]);
    if !r.is_zero() { res.wrapping_add(ONE) } else { res }
}

#[inline]
fn div_up(a: U256, b: U256) -> U256 {
    let (q, r) = a.div_rem(b);
    if !r.is_zero() { q.wrapping_add(ONE) } else { q }
}

// TickMath (exact Uniswap v3)
const MAGICS: [U256; 20] = [
    U256([0xaa2d_162d_1a59_4001, 0xfffc_b933_bd6f_ad37, 0, 0]),
    U256([0x59a4_6990_580e_213a, 0xfff9_7272_373d_4132, 0, 0]),
    U256([0xef12_357c_f3c7_fdcc, 0xfff2_e50f_5f65_6932, 0, 0]),
    U256([0x1c36_24ea_a094_1cd0, 0xffe5_caca_7e10_e4e6, 0, 0]),
    U256([0xc9db_5883_5c92_6644, 0xffcb_9843_d60f_6159, 0, 0]),
    U256([0x472e_6896_dfb2_54c0, 0xff97_3b41_fa98_c081, 0, 0]),
    U256([0x43ec_78b3_26b5_2861, 0xff2e_a164_66c9_6a38, 0, 0]),
    U256([0x11c4_61f1_969c_3053, 0xfe5d_ee04_6a99_a2a8, 0, 0]),
    U256([0xdcff_c83b_479a_a3a4, 0xfcbe_86c7_900a_88ae, 0, 0]),
    U256([0x6f2b_074c_f781_5e54, 0xf987_a725_3ac4_1317, 0, 0]),
    U256([0x940c_7a39_8e4b_70f3, 0xf339_2b08_22b7_0005, 0, 0]),
    U256([0x43b2_9c7f_a6e8_89d9, 0xe715_9475_a2c2_9b74, 0, 0]),
    U256([0x845a_d8f7_92aa_5825, 0xd097_f3bd_fd20_22b8, 0, 0]),
    U256([0x8a65_dc1f_90e0_61e5, 0xa9f7_4646_2d87_0fdf, 0, 0]),
    U256([0x90bb_3df6_2baf_32f7, 0x70d8_69a1_56d2_a1b8, 0, 0]),
    U256([0x8123_1505_542f_cfa6, 0x31be_135f_97d0_8fd9, 0, 0]),
    U256([0xc677_de54_f3e9_9bc9, 0x09aa_508b_5b7a_84e1, 0, 0]),
    U256([0x6699_c329_225e_e604, 0x005d_6af8_dedb_8119, 0, 0]),
    U256([0x1ea9_2604_1bed_fe98, 0x0000_2216_e584_f5fa, 0, 0]),
    U256([0x91f7_dc42_444e_8fa2, 0x0000_0000_048a_1703, 0, 0]),
];

const LOG_SQRT_10001_MUL: U256 = U256([0xa301_d710_5577_4c85, 0x0000_0000_0000_3627, 0, 0]);
const TICK_LOW_OFFSET: U256 = U256([0x5af0_12a1_9d00_3aaa, 0x028f_6481_ab7f_045a, 0, 0]);
const TICK_HI_OFFSET: U256 = U256([0x455e_2607_99a0_632f, 0xdb2d_f09e_8195_9a81, 0, 0]);

#[inline]
fn mul_shr128(ratio: U256, magic: U256) -> U256 {
    let p = ratio.wrapping_mul(magic);
    U256([p.0[2], p.0[3], 0, 0])
}

fn get_sqrt_ratio_at_tick(tick: i32) -> U256 {
    let abs_tick = tick.unsigned_abs() as u64;
    let mut ratio = if (abs_tick & 1) != 0 { MAGICS[0] } else { Q128 };
    for bit in 1..20 {
        if (abs_tick & (1u64 << bit)) != 0 {
            ratio = mul_shr128(ratio, MAGICS[bit]);
        }
    }
    if tick > 0 {
        ratio = MAX_U256.div_rem(ratio).0;
    }
    let shifted = ratio.shr(32);
    if (ratio.0[0] & 0xFFFF_FFFF) != 0 {
        shifted.wrapping_add(ONE)
    } else {
        shifted
    }
}

#[inline]
fn i256_to_tick(v: U256) -> i32 {
    if v.is_negative_i256() {
        -(ZERO.wrapping_sub(v).0[0] as i64 as i32)
    } else {
        v.0[0] as i64 as i32
    }
}

fn get_tick_at_sqrt_ratio(sqrt_p: U256) -> i32 {
    let ratio = sqrt_p.shl(32);
    let msb = ratio.bit_len() - 1;
    let mut r = if msb >= 128 { ratio.shr(msb - 127) } else { ratio.shl(127 - msb) };
    let mut log_2 = if msb >= 128 {
        U256([0, msb - 128, 0, 0])
    } else {
        ZERO.wrapping_sub(U256([0, 128 - msb, 0, 0]))
    };
    let mut bit_pos = 63u64;
    for _ in 0..14 {
        let sq = r.wrapping_mul(r);
        r = sq.shr(127);
        if (r.0[2] & 1) != 0 {
            log_2.0[0] |= 1u64 << bit_pos;
            r = r.shr(1);
        }
        bit_pos -= 1;
    }
    let log_sqrt10001 = log_2.wrapping_mul(LOG_SQRT_10001_MUL);
    let tick_low = i256_to_tick(log_sqrt10001.wrapping_sub(TICK_LOW_OFFSET).sar(128));
    let tick_hi = i256_to_tick(log_sqrt10001.wrapping_add(TICK_HI_OFFSET).sar(128));
    if tick_low == tick_hi {
        tick_low
    } else if get_sqrt_ratio_at_tick(tick_hi).cmp_u(sqrt_p) != std::cmp::Ordering::Greater {
        tick_hi
    } else {
        tick_low
    }
}

// CLMM Swap (strict 1:1 parity with blood_amm::ClmmPool)
#[derive(Clone)]
struct TickInfo {
    liquidity_net: i128,
    fg_out_0: U256,
    fg_out_1: U256,
}

#[derive(Copy, Clone, Eq, PartialEq, Hash)]
struct PositionKey {
    owner: u64,
    tick_lower: i32,
    tick_upper: i32,
}

#[derive(Clone)]
#[allow(dead_code)]
struct Position {
    liquidity: U256,
    fg_in_0: U256,
    fg_in_1: U256,
    owed_0: U256,
    owed_1: U256,
}

#[derive(Clone)]
#[allow(dead_code)]
struct ClmmPool {
    fee_pips: u32,
    protocol_fee_bps: u32,
    sqrt_price_x96: U256,
    tick: i32,
    liquidity: U256,
    fg_0: U256,
    fg_1: U256,
    protocol_fees_0: U256,
    protocol_fees_1: U256,
    reserve_0: U256,
    reserve_1: U256,
    ticks: HashMap<i32, TickInfo>,
    initialized_ticks: Vec<i32>,
    positions: HashMap<PositionKey, Position>,
    position_keys: Vec<PositionKey>,
}

fn get_amount0_delta(a: U256, b: U256, liq: U256, round_up: bool) -> U256 {
    let (lo, hi) = if a.cmp_u(b) != std::cmp::Ordering::Greater { (a, b) } else { (b, a) };
    if liq.is_zero() || lo == hi { return ZERO; }
    let num1 = liq.shl(96);
    let num2 = hi.wrapping_sub(lo);
    if round_up {
        div_up(mul_div_up(num1, num2, hi), lo)
    } else {
        mul_div(num1, num2, hi).div_rem(lo).0
    }
}

fn get_amount1_delta(a: U256, b: U256, liq: U256, round_up: bool) -> U256 {
    let (lo, hi) = if a.cmp_u(b) != std::cmp::Ordering::Greater { (a, b) } else { (b, a) };
    if liq.is_zero() || lo == hi { return ZERO; }
    let diff = hi.wrapping_sub(lo);
    if round_up { mul_div_up(liq, diff, Q96) } else { mul_div(liq, diff, Q96) }
}

fn get_next_sqrt_price_from_input(sqrt_p: U256, liq: U256, amt: U256, zfo: bool) -> U256 {
    if amt.is_zero() { return sqrt_p; }
    if zfo {
        let num1 = liq.shl(96);
        let prod = amt.widening_mul(sqrt_p);
        if (prod.0[4] | prod.0[5] | prod.0[6] | prod.0[7]) == 0 {
            let p = U256([prod.0[0], prod.0[1], prod.0[2], prod.0[3]]);
            let (denom, carry) = num1.overflowing_add(p);
            if !carry {
                return mul_div_up(num1, sqrt_p, denom);
            }
        }
        div_up(num1, num1.div_rem(sqrt_p).0.wrapping_add(amt))
    } else {
        let q = if amt.cmp_u(MAX_U160) != std::cmp::Ordering::Greater {
            amt.shl(96).div_rem(liq).0
        } else {
            mul_div(amt, Q96, liq)
        };
        sqrt_p.wrapping_add(q)
    }
}

fn compute_swap_step(cur: U256, target: U256, liq: U256, rem: U256, fee_pips: u32) -> (U256, U256, U256, U256) {
    let zfo = cur.cmp_u(target) != std::cmp::Ordering::Less;
    let fee_u = U256::from_u64(fee_pips as u64);
    let denom = U256::from_u64(1_000_000);
    let comp = U256::from_u64(1_000_000 - fee_pips as u64);
    let rem_less_fee = mul_div(rem, comp, denom);
    let mut amt_in = if zfo { get_amount0_delta(target, cur, liq, true) } else { get_amount1_delta(cur, target, liq, true) };
    let next = if rem_less_fee.cmp_u(amt_in) != std::cmp::Ordering::Less {
        target
    } else {
        get_next_sqrt_price_from_input(cur, liq, rem_less_fee, zfo)
    };
    let reached = next == target;
    let amt_out = if zfo {
        if !reached { amt_in = get_amount0_delta(next, cur, liq, true); }
        get_amount1_delta(next, cur, liq, false)
    } else {
        if !reached { amt_in = get_amount1_delta(cur, next, liq, true); }
        get_amount0_delta(cur, next, liq, false)
    };
    let fee = if !reached { rem.wrapping_sub(amt_in) } else { mul_div_up(amt_in, fee_u, comp) };
    (next, amt_in, amt_out, fee)
}

impl ClmmPool {
    fn next_initialized_tick(&self, cur_tick: i32, zfo: bool) -> (i32, bool) {
        let pos = self.initialized_ticks.partition_point(|&t| t <= cur_tick);
        if zfo {
            if pos == 0 { (MIN_TICK, false) } else { (self.initialized_ticks[pos - 1], true) }
        } else if pos >= self.initialized_ticks.len() {
            (MAX_TICK, false)
        } else {
            (self.initialized_ticks[pos], true)
        }
    }

    fn quote_swap_exact_in(&self, zfo: bool, amount: U256, limit: U256) -> (U256, U256, U256, i32, u32) {
        let mut p = self.clone();
        let mut rem = amount;
        let mut in_total = ZERO;
        let mut out_total = ZERO;
        let mut fee_total = ZERO;
        let mut pfee_total = ZERO;
        let mut cur_sp = p.sqrt_price_x96;
        let mut cur_tick = p.tick;
        let mut cur_liq = p.liquidity;
        let mut fg_0 = p.fg_0;
        let mut fg_1 = p.fg_1;
        let mut crossed = 0u32;
        let mut crossed_updates: Vec<(i32, U256, U256)> = Vec::new();

        while !rem.is_zero() && cur_sp != limit {
            let step_start = cur_sp;
            let (tick_next, init) = p.next_initialized_tick(cur_tick, zfo);
            let sqrt_next = get_sqrt_ratio_at_tick(tick_next);
            let target = if zfo {
                if sqrt_next.cmp_u(limit) == std::cmp::Ordering::Less { limit } else { sqrt_next }
            } else if sqrt_next.cmp_u(limit) == std::cmp::Ordering::Greater {
                limit
            } else {
                sqrt_next
            };

            let (next_sp, amt_in, amt_out, fee_amt) = if cur_liq.is_zero() {
                (target, ZERO, ZERO, ZERO)
            } else {
                compute_swap_step(cur_sp, target, cur_liq, rem, p.fee_pips)
            };
            cur_sp = next_sp;
            let step_in_fee = amt_in.wrapping_add(fee_amt);
            in_total = in_total.wrapping_add(step_in_fee);
            out_total = out_total.wrapping_add(amt_out);
            fee_total = fee_total.wrapping_add(fee_amt);
            rem = rem.wrapping_sub(step_in_fee);

            let lp_fee = if p.protocol_fee_bps > 0 && !fee_amt.is_zero() {
                let pf = mul_div(fee_amt, U256::from_u64(p.protocol_fee_bps as u64), U256::from_u64(10_000));
                pfee_total = pfee_total.wrapping_add(pf);
                fee_amt.wrapping_sub(pf)
            } else {
                fee_amt
            };
            if !cur_liq.is_zero() && !lp_fee.is_zero() {
                let dfg = mul_div(lp_fee, Q128, cur_liq);
                if zfo { fg_0 = fg_0.wrapping_add(dfg); } else { fg_1 = fg_1.wrapping_add(dfg); }
            }

            if cur_sp == sqrt_next {
                if init {
                    let info = p.ticks.get(&tick_next).unwrap();
                    let new_fg_0 = fg_0.wrapping_sub(info.fg_out_0);
                    let new_fg_1 = fg_1.wrapping_sub(info.fg_out_1);
                    let delta = if zfo { -info.liquidity_net } else { info.liquidity_net };
                    let cur_u128 = (cur_liq.0[0] as u128) | ((cur_liq.0[1] as u128) << 64);
                    let next_u128 = (cur_u128 as i128 + delta) as u128;
                    cur_liq = U256([next_u128 as u64, (next_u128 >> 64) as u64, 0, 0]);
                    crossed_updates.push((tick_next, new_fg_0, new_fg_1));
                    crossed += 1;
                }
                cur_tick = if zfo { tick_next - 1 } else { tick_next };
            } else if cur_sp != step_start {
                cur_tick = get_tick_at_sqrt_ratio(cur_sp);
            }
        }
        // Atomic commit matching Blood ClmmPool.swap
        if zfo {
            p.reserve_0 = p.reserve_0.wrapping_add(in_total);
            p.reserve_1 = p.reserve_1.wrapping_sub(out_total);
            p.protocol_fees_0 = p.protocol_fees_0.wrapping_add(pfee_total);
        } else {
            p.reserve_1 = p.reserve_1.wrapping_add(in_total);
            p.reserve_0 = p.reserve_0.wrapping_sub(out_total);
            p.protocol_fees_1 = p.protocol_fees_1.wrapping_add(pfee_total);
        }
        for (tk, nfg0, nfg1) in crossed_updates {
            if let Some(info) = p.ticks.get_mut(&tk) {
                info.fg_out_0 = nfg0;
                info.fg_out_1 = nfg1;
            }
        }
        p.sqrt_price_x96 = cur_sp;
        p.tick = cur_tick;
        p.liquidity = cur_liq;
        p.fg_0 = fg_0;
        p.fg_1 = fg_1;
        (out_total, fee_total, cur_sp, cur_tick, crossed)
    }
}

// StableSwap 3-pool (strict 1:1 parity with blood_amm::StableSwapPool)
#[derive(Clone)]
#[allow(dead_code)]
struct StableSwapPool {
    amp: u64,
    fee_pips: u32,
    admin_bps: u32,
    tokens: Vec<u64>,
    balances: Vec<U256>,
    admin_fees: Vec<U256>,
    last_d: U256,
}

#[inline]
fn u512_add_u256(a: U512, b: U256) -> U512 {
    let mut out = [0u64; 8];
    let mut carry = 0u128;
    for i in 0..4 {
        let s = (a.0[i] as u128) + (b.0[i] as u128) + carry;
        out[i] = s as u64;
        carry = s >> 64;
    }
    for i in 4..8 {
        let s = (a.0[i] as u128) + carry;
        out[i] = s as u64;
        carry = s >> 64;
    }
    U512(out)
}

fn abs_diff(a: U256, b: U256) -> U256 {
    if a.cmp_u(b) != std::cmp::Ordering::Less { a.wrapping_sub(b) } else { b.wrapping_sub(a) }
}

fn sort3(mut xs: [U256; 3], n: usize) -> [U256; 3] {
    if n >= 2 && xs[0].cmp_u(xs[1]) == std::cmp::Ordering::Greater { xs.swap(0, 1); }
    if n == 3 {
        if xs[1].cmp_u(xs[2]) == std::cmp::Ordering::Greater { xs.swap(1, 2); }
        if xs[0].cmp_u(xs[1]) == std::cmp::Ordering::Greater { xs.swap(0, 1); }
    }
    xs
}

fn get_d_3(bals: &[U256], amp: u64) -> U256 {
    let sum = bals[0].wrapping_add(bals[1]).wrapping_add(bals[2]);
    let sorted = sort3([bals[0], bals[1], bals[2]], 3);
    let ann_u64 = amp * 27;
    let ann = U256::from_u64(ann_u64);
    let ann_m1 = U256::from_u64(ann_u64 - 1);
    let n_u = U256::from_u64(3);
    let np1 = U256::from_u64(4);
    let ann_s = ann.wrapping_mul(sum);
    let mut d = sum;
    for _ in 0..255 {
        let mut d_p = d;
        for k in 0..3 {
            d_p = mul_div(d_p, d, sorted[k].wrapping_mul(n_u));
        }
        let d_prev = d;
        let num = ann_s.wrapping_add(d_p.wrapping_mul(n_u));
        let den = ann_m1.wrapping_mul(d).wrapping_add(np1.wrapping_mul(d_p));
        d = mul_div(num, d, den);
        if abs_diff(d, d_prev).cmp_u(ONE) != std::cmp::Ordering::Greater {
            return d;
        }
    }
    panic!("did not converge");
}

fn solve_y_for_d_3(d: U256, others: &[U256], amp: u64) -> U256 {
    let ann_u64 = amp * 27;
    let ann = U256::from_u64(ann_u64);
    let n_u = U256::from_u64(3);
    let ann_n = U256::from_u64(ann_u64 * 3);
    let two = U256::from_u64(2);
    let sorted = sort3([others[0], others[1], ZERO], 2);
    let mut s_other = ZERO;
    let mut c = d;
    for k in 0..2 {
        s_other = s_other.wrapping_add(sorted[k]);
        c = mul_div_up(c, d, sorted[k].wrapping_mul(n_u));
    }
    c = mul_div_up(c, d, ann_n);
    let b = s_other.wrapping_add(d.div_rem(ann).0);
    let mut y = d;
    for _ in 0..255 {
        let y_prev = y;
        let num = u512_add_u256(y.widening_mul(y), c);
        let den = two.wrapping_mul(y).wrapping_add(b).wrapping_sub(d);
        let (q, rem) = u512_div_rem_u256(num, den);
        let q256 = U256([q.0[0], q.0[1], q.0[2], q.0[3]]);
        y = if !rem.is_zero() { q256.wrapping_add(ONE) } else { q256 };
        if abs_diff(y, y_prev).cmp_u(ONE) != std::cmp::Ordering::Greater {
            return y;
        }
    }
    panic!("solve_y_for_d did not converge");
}

impl StableSwapPool {
    fn quote_exchange(&self, i: usize, j: usize, dx: U256) -> (U256, U256, U256) {
        let mut p = self.clone();
        let d_before = get_d_3(&p.balances, p.amp);
        let x = p.balances[i].wrapping_add(dx);
        let mut others = Vec::with_capacity(2);
        for k in 0..3 {
            if k == i { others.push(x); }
            else if k != j { others.push(p.balances[k]); }
        }
        let y = solve_y_for_d_3(d_before, &others, p.amp);
        let dy_gross = p.balances[j].wrapping_sub(y.wrapping_add(ONE));
        let dy_fee = mul_div_up(dy_gross, U256::from_u64(p.fee_pips as u64), U256::from_u64(1_000_000));
        let dy = dy_gross.wrapping_sub(dy_fee);
        let dy_admin = mul_div(dy_fee, U256::from_u64(p.admin_bps as u64), U256::from_u64(10_000));
        let new_bal_j = p.balances[j].wrapping_sub(dy.wrapping_add(dy_admin));
        let mut nb = p.balances.clone();
        nb[i] = x;
        nb[j] = new_bal_j;
        let d_after = get_d_3(&nb, p.amp);
        assert!(d_after.cmp_u(d_before) != std::cmp::Ordering::Less);
        p.balances[i] = x;
        p.balances[j] = new_bal_j;
        p.admin_fees[j] = p.admin_fees[j].wrapping_add(dy_admin);
        p.last_d = d_after;
        (dy, dy_fee, d_after)
    }
}

fn main() {
    // 1. TickMath roundtrip 100
    let iters_tm = 1_000u64;
    let mut last_acc = 0u64;
    for _ in 0..50 {
        let mut acc = 0u64;
        let mut t = -500_000i32;
        for _ in 0..100 {
            let sp = get_sqrt_ratio_at_tick(t);
            let rt = get_tick_at_sqrt_ratio(sp);
            acc = acc.wrapping_add(sp.0[0] ^ (rt as i64 as u64));
            t += 10_000;
        }
        last_acc = acc;
    }
    let mut samples = Vec::with_capacity(9);
    let mut sink = 0u64;
    for _ in 0..9 {
        let t0 = Instant::now();
        for _ in 0..iters_tm {
            let mut acc = 0u64;
            let mut t = -500_000i32;
            for _ in 0..100 {
                let sp = get_sqrt_ratio_at_tick(t);
                let rt = get_tick_at_sqrt_ratio(sp);
                acc = acc.wrapping_add(sp.0[0] ^ (rt as i64 as u64));
                t += 10_000;
            }
            sink = sink.wrapping_add(acc);
            last_acc = acc;
        }
        samples.push(t0.elapsed().as_nanos() as u64 / iters_tm);
    }
    black_box(sink);
    samples.sort();
    println!("BENCH tick_math_roundtrip_100 {} ns | out={}", samples[4], last_acc);

    // 2. CLMM multi-tick swap
    let bands = [
        (-1_800i32, -1_200i32),
        (-1_200, -600),
        (-600, 0),
        (-300, 300),
        (0, 600),
        (600, 1_200),
        (1_200, 1_800),
    ];
    let liq = 5_000_000_000i128;
    let liq_u256 = U256::from_u64(5_000_000_000);
    let mut ticks: HashMap<i32, TickInfo> = HashMap::new();
    let mut positions: HashMap<PositionKey, Position> = HashMap::new();
    let mut position_keys: Vec<PositionKey> = Vec::new();
    let mut active_liq = 0u128;
    let mut res_0 = ZERO;
    let mut res_1 = ZERO;
    for (idx, (tl, tu)) in bands.into_iter().enumerate() {
        ticks.entry(tl).or_insert(TickInfo { liquidity_net: 0, fg_out_0: ZERO, fg_out_1: ZERO }).liquidity_net += liq;
        ticks.entry(tu).or_insert(TickInfo { liquidity_net: 0, fg_out_0: ZERO, fg_out_1: ZERO }).liquidity_net -= liq;
        let sl = get_sqrt_ratio_at_tick(tl);
        let su = get_sqrt_ratio_at_tick(tu);
        if 0 < tl {
            res_0 = res_0.wrapping_add(get_amount0_delta(sl, su, liq_u256, true));
        } else if 0 < tu {
            active_liq += liq as u128;
            res_0 = res_0.wrapping_add(get_amount0_delta(Q96, su, liq_u256, true));
            res_1 = res_1.wrapping_add(get_amount1_delta(sl, Q96, liq_u256, true));
        } else {
            res_1 = res_1.wrapping_add(get_amount1_delta(sl, su, liq_u256, true));
        }
        let key = PositionKey { owner: (idx as u64) + 1, tick_lower: tl, tick_upper: tu };
        positions.insert(key, Position { liquidity: liq_u256, fg_in_0: ZERO, fg_in_1: ZERO, owed_0: ZERO, owed_1: ZERO });
        position_keys.push(key);
    }
    let mut init_ticks: Vec<i32> = ticks.keys().copied().collect();
    init_ticks.sort();
    let pool = ClmmPool {
        fee_pips: 3_000,
        protocol_fee_bps: 500,
        sqrt_price_x96: Q96,
        tick: 0,
        liquidity: U256::from_u64(active_liq as u64),
        fg_0: ZERO,
        fg_1: ZERO,
        protocol_fees_0: ZERO,
        protocol_fees_1: ZERO,
        reserve_0: res_0,
        reserve_1: res_1,
        ticks,
        initialized_ticks: init_ticks,
        positions,
        position_keys,
    };
    let amt = U256::from_u64(1_000_000_000);
    let limit = MIN_SQRT_RATIO.wrapping_add(ONE);
    let iters_clmm = 2_000u64;
    let mut last_clmm = pool.quote_swap_exact_in(true, amt, limit);
    for _ in 0..50 {
        last_clmm = pool.quote_swap_exact_in(true, amt, limit);
    }
    samples.clear();
    sink = 0;
    for _ in 0..9 {
        let t0 = Instant::now();
        for _ in 0..iters_clmm {
            let r = pool.quote_swap_exact_in(true, amt, limit);
            sink = sink.wrapping_add(r.0.0[0]);
        }
        samples.push(t0.elapsed().as_nanos() as u64 / iters_clmm);
    }
    black_box(sink);
    samples.sort();
    println!(
        "BENCH clmm_multi_tick_swap {} ns | out={}:{}:{}:{}:{}",
        samples[4],
        last_clmm.0.to_dec(),
        last_clmm.1.to_dec(),
        last_clmm.2.to_dec(),
        last_clmm.3,
        last_clmm.4
    );

    // 3. StableSwap 3-pool exchange
    let bal = U256::from_dec("1000000000000000000000");
    let ss_pool = StableSwapPool {
        amp: 200,
        fee_pips: 400,
        admin_bps: 5_000,
        tokens: vec![0, 1, 2],
        balances: vec![bal, bal, bal],
        admin_fees: vec![ZERO, ZERO, ZERO],
        last_d: get_d_3(&[bal, bal, bal], 200),
    };
    let dx = U256::from_dec("150000000000000000000");
    let iters_ss = 2_000u64;
    let mut last_ss = ss_pool.quote_exchange(0, 2, dx);
    for _ in 0..50 {
        last_ss = ss_pool.quote_exchange(0, 2, dx);
    }
    samples.clear();
    sink = 0;
    for _ in 0..9 {
        let t0 = Instant::now();
        for _ in 0..iters_ss {
            let r = ss_pool.quote_exchange(0, 2, dx);
            sink = sink.wrapping_add(r.0.0[0]);
        }
        samples.push(t0.elapsed().as_nanos() as u64 / iters_ss);
    }
    black_box(sink);
    samples.sort();
    println!(
        "BENCH stableswap_3pool_exchange {} ns | out={}:{}:{}",
        samples[4],
        last_ss.0.to_dec(),
        last_ss.1.to_dec(),
        last_ss.2.to_dec()
    );
}
