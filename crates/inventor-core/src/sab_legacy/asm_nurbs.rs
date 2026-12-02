//! Explicit ASM splines with a bounded default trailer.
//!
//! The profile was observed on ASM 22700 records whose embedded subtype
//! version is 22601, and is accepted for every supported ASM save version as
//! long as the embedded version does not exceed the save version and the
//! record matches the explicit grammar exactly (otherwise it stays raw).
//! This is an observed profile, not a general procedural subtype interpreter.
//! Support surfaces, pcurves, subtype references, reversal, non-default trailer
//! fields and nonzero fitting tolerances are deliberately not admitted.

use acis_core::{
    AcisValue, BSplineCurveEntity, BSplineSurfaceEntity, Entity, ParameterRange, RawEntity, Vec3,
};

pub(crate) struct Reader<'a> {
    pub(crate) values: &'a [AcisValue],
    pub(crate) pos: usize,
}
impl Reader<'_> {
    pub(crate) fn take(&mut self) -> Result<&AcisValue, String> {
        let v = self
            .values
            .get(self.pos)
            .ok_or("truncated explicit ASM spline")?;
        self.pos += 1;
        Ok(v)
    }
    pub(crate) fn byte(&mut self, expected: u8) -> Result<(), String> {
        if matches!(self.take()?, AcisValue::Bytes(v) if v == &[expected]) {
            Ok(())
        } else {
            Err(format!("explicit ASM spline expected tag {expected}"))
        }
    }
    pub(crate) fn word(&mut self, expected: &str) -> Result<(), String> {
        if matches!(self.take()?, AcisValue::String(v) if v == expected) {
            Ok(())
        } else {
            Err(format!("explicit ASM spline expected {expected}"))
        }
    }
    pub(crate) fn integer(&mut self) -> Result<usize, String> {
        match self.take()? {
            AcisValue::Integer(v) => v
                .to_string()
                .parse()
                .map_err(|_| "invalid ASM spline integer".into()),
            _ => Err("expected ASM spline integer".into()),
        }
    }
    pub(crate) fn int(&mut self, expected: usize) -> Result<(), String> {
        if self.integer()? == expected {
            Ok(())
        } else {
            Err("unqualified ASM spline field".into())
        }
    }
    pub(crate) fn number(&mut self) -> Result<f64, String> {
        let v = match self.take()? {
            AcisValue::Float(v) => *v,
            AcisValue::Integer(v) => v
                .to_string()
                .parse()
                .map_err(|_| "invalid ASM spline number")?,
            _ => return Err("expected ASM spline number".into()),
        };
        if v.is_finite() {
            Ok(v)
        } else {
            Err("nonfinite ASM spline number".into())
        }
    }
    pub(crate) fn scalar(&mut self, expected: f64) -> Result<(), String> {
        if self.number()? == expected {
            Ok(())
        } else {
            Err("unqualified ASM spline scalar".into())
        }
    }
    pub(crate) fn bound(&mut self) -> Result<Option<f64>, String> {
        match self.take()? {
            AcisValue::Bytes(v) if v == &[0x0b] => Ok(None),
            AcisValue::Bytes(v) if v == &[0x0a] => Ok(Some(self.number()?)),
            _ => Err("invalid ASM spline bound".into()),
        }
    }
    pub(crate) fn range(&mut self) -> Result<Option<ParameterRange>, String> {
        Ok(Some(ParameterRange {
            lower: self.bound()?,
            upper: self.bound()?,
        }))
    }
    pub(crate) fn knots(
        &mut self,
        degree: usize,
        count: usize,
    ) -> Result<(Vec<f64>, Vec<usize>, usize), String> {
        if !(1..=16).contains(&degree) || !(2..=4096).contains(&count) {
            return Err("ASM spline knot/degree limit".into());
        }
        let mut knots = Vec::with_capacity(count);
        let mut mult = Vec::with_capacity(count);
        for _ in 0..count {
            knots.push(self.number()?);
            mult.push(self.integer()?);
        }
        if mult[0] != degree || mult[count - 1] != degree {
            return Err("unqualified ASM endpoint convention".into());
        }
        mult[0] += 1;
        mult[count - 1] += 1;
        let length = mult
            .iter()
            .try_fold(0usize, |a, b| a.checked_add(*b))
            .ok_or("knot overflow")?;
        let poles = length.checked_sub(degree + 1).ok_or("invalid pole count")?;
        knot_vector(degree, &knots, &mult, poles)?;
        Ok((knots, mult, poles))
    }
    pub(crate) fn poles(
        &mut self,
        count: usize,
        rational: bool,
    ) -> Result<(Vec<Vec3>, Vec<f64>), String> {
        if count > 1_000_000 {
            return Err("ASM spline pole limit".into());
        }
        // Check the remaining input before allocating untrusted counts.
        let width = if rational { 4 } else { 3 };
        if count > (self.values.len() - self.pos) / width {
            return Err("truncated ASM spline poles".into());
        }
        let mut poles = Vec::with_capacity(count);
        let mut weights = Vec::with_capacity(count);
        for _ in 0..count {
            poles.push((self.number()?, self.number()?, self.number()?).into());
            weights.push(if rational { self.number()? } else { 1. });
        }
        Ok((poles, weights))
    }
    fn discontinuities(&mut self, knots: &[f64]) -> Result<(), String> {
        // Only empty first/second derivative lists and the complete list of
        // interior knot breaks have been qualified in this explicit profile.
        self.int(0)?;
        self.int(0)?;
        self.int(knots.len() - 2)?;
        for &k in &knots[1..knots.len() - 1] {
            self.scalar(k)?;
        }
        Ok(())
    }
    fn default_interval(&mut self) -> Result<(), String> {
        // Retained verbatim in RawEntity. No chart transformation is inferred
        // from this observed default trailer (F 1 F 0).
        self.byte(0x0a)?;
        self.scalar(1.)?;
        self.byte(0x0a)?;
        self.scalar(0.)
    }
}

pub(crate) fn decode(raw: &RawEntity, save_version: u32) -> Result<Option<Entity>, String> {
    let kind = match (raw.type_name.as_str(), raw.values.get(3)) {
        ("intcurve-curve", Some(AcisValue::String(s))) if s == "exact_int_cur" => 1,
        ("spline-surface", Some(AcisValue::String(s))) if s == "exact_spl_sur" => 2,
        _ => return Ok(None),
    };
    let mut r = Reader {
        values: &raw.values,
        pos: 0,
    };
    let pattern = match r.take()? {
        AcisValue::Reference(v) => *v,
        _ => return Err("invalid spline pattern".into()),
    };
    r.byte(0x0b)?; // Forward only; reversed parameter charts remain raw.
    r.byte(0x0f)?;
    r.word(if kind == 1 {
        "exact_int_cur"
    } else {
        "exact_spl_sur"
    })?;
    // The embedded subtype version (22000, 22220, 22502 and 22601 observed) is
    // recorded in the raw record; it may not exceed the container's save version.
    let embedded = r.integer()?;
    if !(20000..=save_version as usize).contains(&embedded) {
        return Err("unqualified embedded ASM spline version".into());
    }
    r.int(0)?; // Full representation.
    let rational = match r.take()? {
        AcisValue::String(s) if s == "nubs" => false,
        AcisValue::String(s) if s == "nurbs" => true,
        _ => return Err("unqualified spline representation".into()),
    };
    let ud = r.integer()?;
    let entity = if kind == 1 {
        r.int(0)?; // Open closure.
        let n = r.integer()?;
        let (knots, multiplicities, count) = r.knots(ud, n)?;
        let (poles, weights) = r.poles(count, rational)?;
        r.scalar(0.)?; // Exact representation: no fitted approximation admitted.
        r.word("null_surface")?;
        r.word("null_surface")?;
        r.word("nullbs")?;
        r.word("nullbs")?;
        r.byte(0x0b)?;
        r.byte(0x0b)?; // Unbounded support interval.
        r.discontinuities(&knots)?;
        r.int(0)?;
        r.default_interval()?;
        r.int(0)?;
        r.int(0)?;
        r.byte(0x10)?;
        let curve = BSplineCurveEntity {
            raw: raw.clone(),
            pattern,
            degree: ud,
            knots,
            multiplicities,
            poles,
            weights,
            parameter_range: r.range()?,
            fit_tolerance: 0.,
        };
        curve.validate()?;
        Entity::BSplineCurve(curve)
    } else {
        let vd = r.integer()?;
        for _ in 0..4 {
            r.int(0)?;
        } // Open/open and no U/V singularities.
        let un = r.integer()?;
        let vn = r.integer()?;
        let (u_knots, u_multiplicities, u_count) = r.knots(ud, un)?;
        let (v_knots, v_multiplicities, v_count) = r.knots(vd, vn)?;
        let count = u_count
            .checked_mul(v_count)
            .ok_or("surface pole overflow")?;
        let (poles, weights) = r.poles(count, rational)?;
        r.scalar(0.)?;
        r.discontinuities(&u_knots)?;
        r.discontinuities(&v_knots)?;
        r.byte(0x0b)?;
        r.default_interval()?;
        r.default_interval()?;
        r.int(0)?;
        r.byte(0x10)?;
        let u_range = r.range()?;
        let v_range = r.range()?;
        // In this forward, explicit chart the saved bounds use the knot
        // parameters unchanged. validate() requires a nonempty subdomain;
        // the consumer must also keep every face trim inside these bounds.
        let surface = BSplineSurfaceEntity {
            raw: raw.clone(),
            pattern,
            u_degree: ud,
            v_degree: vd,
            u_knots,
            v_knots,
            u_multiplicities,
            v_multiplicities,
            u_count,
            v_count,
            poles,
            weights,
            reversed: false,
            u_range,
            v_range,
            fit_tolerance: 0.,
        };
        surface.validate()?;
        Entity::BSplineSurface(surface)
    };
    if r.pos != r.values.len() {
        return Err("unconsumed ASM spline trailer".into());
    }
    Ok(Some(entity))
}

pub(crate) fn knot_vector(
    degree: usize,
    knots: &[f64],
    mults: &[usize],
    count: usize,
) -> Result<Vec<f64>, String> {
    if !(1..=16).contains(&degree)
        || !(2..=4096).contains(&knots.len())
        || knots.len() != mults.len()
        || !knots.iter().all(|x| x.is_finite())
        || knots.windows(2).any(|w| w[0] >= w[1])
        || mults[0] != degree + 1
        || mults[mults.len() - 1] != degree + 1
        || mults[1..mults.len() - 1]
            .iter()
            .any(|m| *m == 0 || *m > degree)
    {
        return Err("invalid/non-clamped B-spline knots, degree or multiplicities".into());
    }
    let length = mults
        .iter()
        .try_fold(0usize, |a, b| a.checked_add(*b))
        .ok_or("knot size overflow")?;
    if length > 65536 || count.checked_add(degree + 1) != Some(length) {
        return Err("B-spline knot/pole count mismatch".into());
    }
    Ok(knots
        .iter()
        .zip(mults)
        .flat_map(|(k, m)| std::iter::repeat_n(*k, *m))
        .collect())
}
