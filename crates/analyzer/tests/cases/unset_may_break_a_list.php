<?php

declare(strict_types=1);

/** @param list{string, int} $pair */
function unset_unknown_index(array $pair, int $index): bool
{
    unset($pair[$index]);

    return array_is_list($pair);
}

/** @param list{int, ...<int>} $list */
function unset_index_past_the_known_items(array $list): bool
{
    unset($list[3]);

    return array_is_list($list);
}

/** @param list{0: int, 1?: int} $list */
function unset_first_of_two(array $list): bool
{
    unset($list[0]);

    return array_is_list($list);
}

/** @param array{a: int, b?: int} $shape */
function unset_the_only_required_item(array $shape): bool
{
    unset($shape['a']);

    return $shape === [];
}

/** @return 'list' */
function unset_the_item_after_a_gap(): string
{
    $items = [0 => 'x', 2 => 'y'];
    unset($items[2]);

    // @mago-expect analysis:redundant-type-comparison,redundant-condition
    return array_is_list($items) ? 'list' : 'gap';
}

function unset_an_unknown_item_around_a_gap(int $index): bool
{
    $items = [0 => 'x', 2 => 'y'];
    unset($items[$index]);

    return array_is_list($items);
}
