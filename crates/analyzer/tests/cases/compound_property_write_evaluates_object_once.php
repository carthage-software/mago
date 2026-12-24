<?php

declare(strict_types=1);

final class Counter
{
    public string $label = '';
    public int $count = 0;
    public ?string $note = null;
}

/** @return 1 */
function concat_once(): int
{
    $counters = [new Counter()];
    $index = 0;
    $counters[$index++]->label .= 'x';

    return $index;
}

/** @return 1 */
function add_once(): int
{
    $counters = [new Counter()];
    $index = 0;
    $counters[$index++]->count += 2;

    return $index;
}

/** @return 1 */
function coalesce_once(): int
{
    $counters = [new Counter()];
    $index = 0;
    $counters[$index++]->note ??= 'x';

    return $index;
}

/** @return 1 */
function increment_once(): int
{
    $counters = [new Counter()];
    $index = 0;
    $counters[$index++]->count++;

    return $index;
}
