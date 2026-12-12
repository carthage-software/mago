<?php

declare(strict_types=1);

/**
 * @throws RuntimeException
 */
function item_write_after_try_may_fail(): void
{
    if (rand(0, 1) === 1) {
        throw new RuntimeException('failed');
    }
}

/**
 * @return non-empty-list<int>
 */
function item_write_after_try(): array
{
    try {
        item_write_after_try_may_fail();
        $list = [1];
    } catch (RuntimeException) {
    }

    $list[] = 2;

    return $list;
}

function read_after_try(): int
{
    try {
        item_write_after_try_may_fail();
        $count = 1;
    } catch (RuntimeException) {
    }

    // @mago-expect analysis:possibly-undefined-variable
    return $count;
}
