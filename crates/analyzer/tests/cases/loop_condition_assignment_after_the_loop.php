<?php

declare(strict_types=1);

final class LoopConditionNode
{
    public ?LoopConditionNode $next = null;
}

function loop_condition_node(): ?LoopConditionNode
{
    return new LoopConditionNode();
}

function loop_condition_text(): ?string
{
    return 'a';
}

/** @return array<string, int>|false */
function loop_condition_row(): array|false
{
    return false;
}

function left_of_an_and(LoopConditionNode $node): void
{
    while (($node = loop_condition_node()) && rand(0, 1) === 1) {
        echo $node::class;
    }

    \Mago\confirm($node, 'LoopConditionNode|null');
}

function left_of_an_and_over_another_type(int $value): void
{
    while (($value = loop_condition_node()) && rand(0, 1) === 1) {
        $value = 'a';
    }

    \Mago\confirm($value, 'LoopConditionNode|null');
}

function right_of_an_and(int $value): void
{
    while (rand(0, 1) === 1 && ($value = loop_condition_node())) {
        echo 'a';
    }

    \Mago\confirm($value, 'LoopConditionNode|int|null');
}

function in_a_for(LoopConditionNode $node): void
{
    for (; ($node = loop_condition_node()) && rand(0, 1) === 1;) {
        echo 'a';
    }

    \Mago\confirm($node, 'LoopConditionNode|null');
}

function beside_a_break(LoopConditionNode $node): void
{
    while (($node = loop_condition_node()) && rand(0, 1) === 1) {
        if (rand(0, 1) === 1) {
            break;
        }
    }

    \Mago\confirm($node, 'LoopConditionNode|null');
}

/** @param array<string, int> $row */
function in_a_call(array $row): void
{
    while (is_array($row = loop_condition_row())) {
        echo count($row);
    }

    \Mago\confirm($row, 'false');
}

function in_a_negated_call(string $text): void
{
    while (!is_null($text = loop_condition_text())) {
        echo $text;
    }

    \Mago\confirm($text, 'null');
}

function in_a_call_of_an_and(string $text): void
{
    while (is_string($text = loop_condition_text()) && $text !== 'end') {
        echo $text;
    }

    \Mago\confirm($text, 'null|string(\'end\')');
}

function in_a_ternary(int $value): void
{
    while (rand(0, 1) === 1 ? ($value = loop_condition_node()) : false) {
        echo 'a';
    }

    \Mago\confirm($value, 'LoopConditionNode|int|null');
}

function before_decrement(): void
{
    $count = 10;
    while (--$count) {
        echo $count;
    }

    \Mago\confirm($count, 'int(0)');
}

function in_a_closure(string $text): void
{
    while (array_filter([1], static fn(int $value): bool => ($text = $value) > rand(0, 3))) {
        echo 'a';
    }

    \Mago\confirm($text, 'string');
}
