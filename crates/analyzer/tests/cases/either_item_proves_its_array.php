<?php

declare(strict_types=1);

/** @param array{pair?: array{left?: int, right?: int}|null} $data */
function either_item_is_set(array $data): int
{
    if (isset($data['pair']['left']) || isset($data['pair']['right'])) {
        return count($data['pair']);
    }

    return 0;
}

/** @param array{left?: int, right?: int}|null $pair */
function either_item_is_not_empty(?array $pair): int
{
    return !empty($pair['left']) || !empty($pair['right']) ? count($pair) : 0;
}

/** @param array{left?: int, right?: int}|null $pair */
function leaves_when_neither_is_set(?array $pair, bool $flag): int
{
    if (!$flag || (!isset($pair['left']) && !isset($pair['right']))) {
        return 0;
    }

    return count($pair);
}

/** @param array{pair?: array{left?: int, right?: int}} $data */
function in_a_group_of_cases(array $data): int
{
    switch (true) {
        case isset($data['pair']['left']):
        case isset($data['pair']['right']):
            return count($data['pair']);
        default:
            return 0;
    }
}

/** @param array{pair?: array{left?: int, right?: int}} $data */
function in_a_match_arm(array $data): int
{
    return match (true) {
        isset($data['pair']['left']), isset($data['pair']['right']) => count($data['pair']),
        default => 0,
    };
}

/** @param array{left?: int, right?: int}|null $pair */
function other_operand_says_nothing_of_it(?array $pair, bool $flag): void
{
    if ($flag || isset($pair['left'])) {
        \Mago\confirm($pair, 'array{\'left\'?: int, \'right\'?: int}|null');
    }

    if (isset($pair['left']) || isset($pair['right'])) {
        return;
    }

    \Mago\confirm($pair, 'array{}|null');
}

/** @param list<int>|null $numbers */
function counted_array_is_not_null(?array $numbers): void
{
    // @mago-expect analysis:possibly-null-argument
    if (count($numbers) > 0) {
        \Mago\confirm($numbers, 'non-empty-list<int>');
    }
}
