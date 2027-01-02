<?php

declare(strict_types=1);

final class LeftOperandAssignment
{
    public ?string $name = null;
}

function left_operand_assignment(): ?LeftOperandAssignment
{
    return new LeftOperandAssignment();
}

function left_operand_assigns(LeftOperandAssignment $value): void
{
    $value->name = null;
    $both = ($value = left_operand_assignment()) && rand(0, 1) === 1;
    \Mago\confirm($value?->name, 'null|string');
    \Mago\confirm($both, 'bool');
}

function left_operand_assigns_in_a_switch(LeftOperandAssignment $value): void
{
    $value->name = null;
    switch (true) {
        case ($value = left_operand_assignment()) && rand(0, 1) === 1:
            return;
        default:
            \Mago\confirm($value?->name, 'null|string');
    }

    \Mago\confirm($value?->name, 'null|string');
}

function left_operand_assigns_in_a_match(LeftOperandAssignment $value): ?string
{
    $value->name = null;

    return match (true) {
        ($value = left_operand_assignment()) && rand(0, 1) === 1 => 'a',
        default => \Mago\confirm($value?->name, 'null|string'),
    };
}

function left_operand_assigns_in_a_while(LeftOperandAssignment $value): void
{
    $value->name = null;
    while (($value = left_operand_assignment()) && rand(0, 1) === 1) {
        \Mago\confirm($value->name, 'null|string');
    }

    \Mago\confirm($value?->name, 'null|string');
}
