use chumsky::{error::{self, RichPattern}, prelude::*, text::{ascii::ident, keyword}};
use chumsky::error::Rich;
use chumsky::extra;
use chumsky_collector::{SatisfiableCollector, combinators::CollectorsExt};
#[derive(Debug, Clone, Copy)]
pub struct Equality<'src>(&'src str, &'src str);
#[derive(Debug, Clone, Copy)]
pub struct PrintHello;
fn equality<'src>() -> impl Parser<'src, &'src str, Equality<'src>, extra::Err<Rich<'src, char>>> {
    ident().then_ignore(just("==")).then(ident()).map(|(l, r)| Equality(l, r)).padded()
}
fn printhello<'src>() -> impl Parser<'src, &'src str, PrintHello, extra::Err<Rich<'src, char>>> {
    keyword("print(hello)").to(PrintHello).padded()
}

fn collector<'src>() -> impl Parser<'src, &'src str, (Equality<'src>, PrintHello), extra::Err<Rich<'src, char>>> {
    equality().build_collector().or(printhello().build_collector()).to_parser()
}

fn main() {
    println!("what");
    let parsed = collector().parse(" a==b pr");
    println!("{}", parsed.errors().next().unwrap().reason().to_string());
}