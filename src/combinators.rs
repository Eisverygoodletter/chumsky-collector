use chumsky::{Parser, extra::ParserExtra, input::Input};

use crate::{ExactSizeSat, SatisfiableCollector, SingleSat};

pub fn choice_collect_n<'src, I, O, E, P, const N: usize>(parsers: [P; N]) -> ExactSizeSat<SingleSat<P, O>, N>
where
    I: Input<'src>,
    E: ParserExtra<'src, I>,
    P: Parser<'src, I, O, E>,
{
    let mut iter = parsers.into_iter().map(SingleSat::new);
    ExactSizeSat::new(std::array::from_fn(|_| iter.next().expect("Wrong size")))
}

pub trait CollectorsExt<'src, I, O, E>: Parser<'src, I, O, E>
    where
        I: Input<'src>,
        E: ParserExtra<'src, I>
{
    fn build_collector(self) -> impl SatisfiableCollector<'src, I, O, E>
        where Self: Sized
    {
        SingleSat::new(self)
    }
}
impl<'src, I, O, E, P> CollectorsExt<'src, I, O, E> for P
    where
        I: Input<'src>,
        E: ParserExtra<'src, I>,
        P: Parser<'src, I, O, E>
{}