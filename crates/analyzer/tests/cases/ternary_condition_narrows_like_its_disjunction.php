<?php

declare(strict_types=1);

interface TernaryConditionNode
{
}

final class TernaryConditionLeft implements TernaryConditionNode
{
    public function __construct(
        public TernaryConditionNode $child,
    ) {}
}

final class TernaryConditionRight implements TernaryConditionNode
{
    public function __construct(
        public TernaryConditionNode $child,
    ) {}
}

/**
 * @throws LogicException
 */
function ternary_condition_narrows_both_arms(bool $left, TernaryConditionNode $node): TernaryConditionNode
{
    if ($left ? $node instanceof TernaryConditionLeft : $node instanceof TernaryConditionRight) {
        return $node->child;
    }

    throw new LogicException();
}

function ternary_condition_takes_node(TernaryConditionNode $node): void
{
    echo $node::class;
}

function ternary_condition_takes_left_or_null(?TernaryConditionLeft $node): void
{
    echo $node?->child::class;
}

function ternary_condition_on_different_variables(bool $left, TernaryConditionNode $a, TernaryConditionNode $b): bool
{
    if ($left ? $a instanceof TernaryConditionLeft : $b instanceof TernaryConditionRight) {
        return $a instanceof TernaryConditionLeft;
    }

    return false;
}

function ternary_condition_with_a_truthy_arm(?TernaryConditionNode $node): void
{
    if ($node === null ? true : $node instanceof TernaryConditionLeft) {
        ternary_condition_takes_left_or_null($node);
    } else {
        ternary_condition_takes_node($node);
    }
}
