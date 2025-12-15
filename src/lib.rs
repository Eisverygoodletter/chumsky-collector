use chumsky::{
    error::{Error, LabelError},
    extra::Err,
};
use std::{
    any,
    cell::{Cell, RefCell},
};

use chumsky::{
    Parser,
    extension::v1::{Ext, ExtParser},
    extra::ParserExtra,
    input::Input,
    prelude::{choice, todo},
};

use crate::combinators::CollectorsExt;
pub mod combinators;

/// A collector is a parser which collects previously parsed results before
/// outputting all of them at once. The point of a collector is that you can
/// parse some items, stop, use another collector then continue reusing the
/// original collector for collecting information.
pub trait SatisfiableCollector<'src, I, O, E>
where
    I: Input<'src>,
    E: ParserExtra<'src, I>,
{
    /// A collector is "satisfied" if it is ready to successfully output using
    /// [`SatisfiableCollector::output`] without having an error.
    fn is_satisfied(&self) -> bool;
    /// Tell the collector to parse more items from the input. The collector
    /// should parse as many items as possible and collect them. This function
    /// will fail if the collector fails to parse any items.
    fn parse_more(
        &self,
        inp: &mut chumsky::input::InputRef<'src, '_, I, E>,
    ) -> Result<(), <E as ParserExtra<'src, I>>::Error>;
    /// Produce an output. Note that this may or may not flush out the results
    /// from the collector. Call [`SatisfiableCollector::reset`] to guarantee that the state is reset.
    fn output(
        &self,
        inp: &mut chumsky::input::InputRef<'src, '_, I, E>,
    ) -> Result<O, <E as ParserExtra<'src, I>>::Error>;
    /// Resets the collector to its initial state. This means any previous
    /// output parsing progress is immediately lost.
    fn reset(&self);
    /// Converts this collector into a regular parser compatible with other
    /// chumsky functions. This will also turn the collector greedy and stateless
    /// (immediately output after parsing everything it can).
    fn to_parser(self) -> impl Parser<'src, I, O, E>
    where
        Self: Sized,
    {
        Ext(CollectSat(self))
    }
    /// Produce a new collector that 
    fn or<BO>(self, other: impl SatisfiableCollector<'src, I, BO, E>) -> impl SatisfiableCollector<'src, I, (O, BO), E>
    where Self: Sized {
        ChoiceCollector::new(self, other)
    }
    fn or_parser<BO>(self, other: impl Parser<'src, I, BO, E>) -> impl SatisfiableCollector<'src, I, (O, BO), E>
    where Self: Sized {
        ChoiceCollector::new(self, other.build_collector())
    }
}

pub struct CollectSat<S>(S);
impl<S> CollectSat<S> {
    pub(crate) fn new(collector: S) -> Self {
        Self(collector)
    }
}

impl<'src, I, E, S, O> SatisfiableCollector<'src, I, O, E> for CollectSat<S>
where
    I: Input<'src>,
    E: ParserExtra<'src, I>,
    S: SatisfiableCollector<'src, I, O, E>,
{
    fn is_satisfied(&self) -> bool {
        self.0.is_satisfied()
    }
    fn output(
        &self,
        inp: &mut chumsky::input::InputRef<'src, '_, I, E>,
    ) -> Result<O, <E as ParserExtra<'src, I>>::Error> {
        self.0.output(inp)
    }
    fn parse_more(
        &self,
        inp: &mut chumsky::input::InputRef<'src, '_, I, E>,
    ) -> Result<(), <E as ParserExtra<'src, I>>::Error> {
        self.0.parse_more(inp)
    }
    fn reset(&self) {
        self.0.reset();
    }
}

impl<'src, I, O, E, S> ExtParser<'src, I, O, E> for CollectSat<S>
where
    I: Input<'src>,
    E: ParserExtra<'src, I>,
    S: SatisfiableCollector<'src, I, O, E>,
{
    fn parse(
        &self,
        inp: &mut chumsky::input::InputRef<'src, '_, I, E>,
    ) -> Result<O, <E as ParserExtra<'src, I>>::Error> {
        self.0.parse_more(inp)?;
        let out = self.0.output(inp);
        self.reset();
        out
    }
}

pub struct SingleSat<P, O> {
    parser: P,
    output: RefCell<Option<O>>,
}
impl<P, O> SingleSat<P, O> {
    pub fn new(parser: P) -> Self {
        Self { parser, output: RefCell::new(None) }
    }
}
impl<'src, I, O, E, P> SatisfiableCollector<'src, I, O, E> for SingleSat<P, O>
where
    P: Parser<'src, I, O, E>,
    E: ParserExtra<'src, I>,
    I: Input<'src>,
{
    fn is_satisfied(&self) -> bool {
        self.output.borrow().is_some()
    }
    fn parse_more(
        &self,
        inp: &mut chumsky::input::InputRef<'src, '_, I, E>,
    ) -> Result<(), <E as ParserExtra<'src, I>>::Error> {
        if self.output.borrow().is_some() {
            // do nothing
            let cursor = inp.cursor();
            Err(E::Error::expected_found(None, None, inp.span_since(&cursor)))
        } else {
            let res = inp.parse(&self.parser)?;
            *self.output.borrow_mut() = Some(res);
            Ok(())
        }
    }
    fn output(
        &self,
        inp: &mut chumsky::input::InputRef<'src, '_, I, E>,
    ) -> Result<O, <E as ParserExtra<'src, I>>::Error> {
        if let Some(output) = self.output.borrow_mut().take() {
            Ok(output)
        } else {
            inp.parse(&self.parser)
        }
    }
    fn reset(&self) {
        *self.output.borrow_mut() = None;
    }
}

pub struct ExactSizeSat<S, const N: usize> {
    collectors: [S; N],
    satisfied: Cell<usize>,
}
impl<S, const N: usize> ExactSizeSat<S, N> {
    pub(crate) fn new(collectors: [S; N]) -> Self {
        Self { collectors, satisfied: Cell::new(0) }
    }
}

impl<'src, I, O, E, S, const N: usize> SatisfiableCollector<'src, I, [O; N], E>
    for ExactSizeSat<S, N>
where
    I: Input<'src>,
    E: ParserExtra<'src, I>,
    S: SatisfiableCollector<'src, I, O, E>,
{
    fn is_satisfied(&self) -> bool {
        self.satisfied.get() == N
    }
    fn parse_more(
        &self,
        inp: &mut chumsky::input::InputRef<'src, '_, I, E>,
    ) -> Result<(), <E as ParserExtra<'src, I>>::Error> {
        loop {
            let mut progress = false;
            for collector in self.collectors.iter() {
                let was_satisfied = collector.is_satisfied();
                if let Ok(()) = collector.parse_more(inp) {
                    let is_satisfied_now = collector.is_satisfied();
                    if is_satisfied_now && !was_satisfied {
                        self.satisfied.update(|v| v + 1);
                    }
                    progress = true;
                }
            }
            if !progress {
                break;
            }
        }
        Ok(())
    }
    fn output(
        &self,
        inp: &mut chumsky::input::InputRef<'src, '_, I, E>,
    ) -> Result<[O; N], <E as ParserExtra<'src, I>>::Error> {
        if self.is_satisfied() {
            // just output everything
            let mut output_iterator = self
                .collectors
                .iter()
                .map(|c| c.output(inp).unwrap_or_else(|_| unreachable!()));
            let output_array = std::array::from_fn(|_| output_iterator.next().unwrap());
            Ok(output_array)
        } else {
            let merged_error = self
                .collectors
                .iter()
                .filter_map(|c| c.output(inp).err())
                .reduce(|a, b| a.merge(b))
                .expect("Missing error output");
            Err(merged_error)
        }
    }
    fn reset(&self) {
        for collector in self.collectors.iter() {
            collector.reset();
        }
        self.satisfied.set(0);
    }
}
pub struct ChoiceCollector<A, B> {
    first: A,
    second: B,
}
impl<A, B> ChoiceCollector<A, B> {
    pub(crate) fn new(a: A, b: B) -> Self {
        Self { first: a, second: b }
    }
}
impl<'src, I, E, A, B, AO, BO> SatisfiableCollector<'src, I, (AO, BO), E> for ChoiceCollector<A, B>
where
    I: Input<'src>,
    E: ParserExtra<'src, I>,
    A: SatisfiableCollector<'src, I, AO, E>,
    B: SatisfiableCollector<'src, I, BO, E>,
{
    fn is_satisfied(&self) -> bool {
        self.first.is_satisfied() && self.second.is_satisfied()
    }
    fn output(
        &self,
        inp: &mut chumsky::input::InputRef<'src, '_, I, E>,
    ) -> Result<(AO, BO), <E as ParserExtra<'src, I>>::Error> {
        let first_output = self.first.output(inp);
        let second_output = self.second.output(inp);
        match (first_output, second_output) {
            (Ok(first), Ok(second)) => Ok((first, second)),
            (Err(first_err), Ok(_)) => Err(first_err),
            (Ok(_), Err(second_err)) => Err(second_err),
            (Err(first_err), Err(second_err)) => Err(first_err.merge(second_err)),
        }
    }
    fn parse_more(
        &self,
        inp: &mut chumsky::input::InputRef<'src, '_, I, E>,
    ) -> Result<(), <E as ParserExtra<'src, I>>::Error> {
        let mut any_progress = false;
        let mut last_first_err = None;
        let mut last_snd_err = None;
        println!("olops");
        loop {
            let mut progress = false;
            let checkpoint = inp.save();
            if let Err(e) = self.first.parse_more(inp) {
                last_first_err = Some(e);
                inp.rewind(checkpoint);
            } else {
                progress = true;
            }
            let checkpoint = inp.save();
            if let Err(e) = self.second.parse_more(inp) {
                last_snd_err = Some(e);
                inp.rewind(checkpoint);
            } else {
                progress = true;
            }
            // check for progress
            if !progress {
                break;
            } else {
                any_progress = true;
            }
        }
        if any_progress {
            Ok(())
        } else {
            match (last_first_err, last_snd_err) {
                (None, None) => unreachable!(),
                (Some(e), None) => Err(e),
                (None, Some(e)) => Err(e),
                (Some(e1), Some(e2)) => Err(e1.merge(e2)),
            }
        }
    }
    fn reset(&self) {
        self.first.reset();
        self.second.reset();
    }
}
