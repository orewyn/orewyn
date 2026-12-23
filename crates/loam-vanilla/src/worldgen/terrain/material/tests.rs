use super::*;

struct YAbove(i32);
struct YAboveEval(i32);

impl MaterialCondition for YAbove {
    fn compile(&self, _: &mut MaterialContext) -> Box<dyn ConditionEvaluator> {
        Box::new(YAboveEval(self.0))
    }
}

impl ConditionEvaluator for YAboveEval {
    fn test(&mut self, ctx: &MaterialContext) -> bool {
        ctx.block_y() >= self.0
    }
}

#[test]
fn sequence_takes_the_first_rule_that_answers() {
    let rule = SequenceRule(vec![
        Box::new(ConditionRule {
            condition: Box::new(YAbove(10)),
            then_run: Box::new(BlockRule(Block::new("minecraft:dirt"))),
        }),
        Box::new(BlockRule(Block::new("minecraft:stone"))),
    ]);
    let mut ctx = MaterialContext::new();
    let mut eval = rule.compile(&mut ctx);
    ctx.update_xz(0, 0, 0, 0);
    ctx.update_y(1, 1, i32::MIN, 12);
    assert_eq!(
        eval.try_apply(&ctx, 0, 12, 0),
        Some(Block::new("minecraft:dirt"))
    );
    ctx.update_y(2, 1, i32::MIN, 3);
    assert_eq!(
        eval.try_apply(&ctx, 0, 3, 0),
        Some(Block::new("minecraft:stone"))
    );
}

#[test]
fn lazy_values_recompute_only_when_their_counter_moves() {
    let mut ctx = MaterialContext::new();
    let mut xz = LazyXz::new();
    let mut y = LazyY::new();
    ctx.update_xz(0, 0, 0, 0);
    let mut calls = 0;
    for _ in 0..3 {
        xz.get(&ctx, || {
            calls += 1;
            1
        });
    }
    assert_eq!(calls, 1);
    ctx.update_y(1, 1, 0, 5);
    xz.get(&ctx, || {
        calls += 1;
        1
    });
    assert_eq!(calls, 1, "a new Y does not move the XZ counter");
    y.get(&ctx, || 1);
    ctx.update_y(1, 1, 0, 6);
    let v = y.get(&ctx, || 2);
    assert_eq!(v, 2);
    ctx.update_xz(1, 0, 0, 0);
    xz.get(&ctx, || {
        calls += 1;
        1
    });
    assert_eq!(calls, 2);
}

struct Fixed(bool);

impl MaterialCondition for Fixed {
    fn compile(&self, _: &mut MaterialContext) -> Box<dyn ConditionEvaluator> {
        Box::new(Fixed(self.0))
    }
}

impl ConditionEvaluator for Fixed {
    fn test(&mut self, _: &MaterialContext) -> bool {
        self.0
    }

    fn constant(&self) -> Option<bool> {
        Some(self.0)
    }
}

#[test]
fn a_condition_that_is_constant_in_the_chunk_is_compiled_away() {
    let when = |holds, block: &str| -> Box<dyn MaterialRule> {
        Box::new(ConditionRule {
            condition: Box::new(Fixed(holds)),
            then_run: Box::new(BlockRule(Block::new(block))),
        })
    };
    let mut ctx = MaterialContext::new();
    let nothing = SequenceRule(vec![when(false, "minecraft:dirt")]).compile(&mut ctx);
    assert!(nothing.never());
    let rule = SequenceRule(vec![
        when(false, "minecraft:dirt"),
        when(true, "minecraft:stone"),
    ]);
    let mut eval = rule.compile(&mut ctx);
    assert!(!eval.never());
    assert_eq!(
        eval.try_apply(&ctx, 0, 0, 0),
        Some(Block::new("minecraft:stone"))
    );
}
