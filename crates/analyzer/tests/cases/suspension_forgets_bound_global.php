<?php

declare(strict_types=1);

/**
 * @return Generator<int, int, mixed, void>
 */
function suspension_global_after_yield(): Generator
{
    /** @var null|string $suspension_last */
    global $suspension_last;
    if ($suspension_last !== null) {
        return;
    }

    yield 1;
    if ($suspension_last !== null) {
        echo $suspension_last;
    }
}

/**
 * @throws Throwable
 */
function suspension_global_after_fiber(): string
{
    /** @var null|string $suspension_last */
    global $suspension_last;
    if ($suspension_last === null) {
        return '';
    }

    Fiber::suspend();

    // @mago-expect analysis:nullable-return-statement,invalid-return-statement
    return $suspension_last;
}
