<?php

declare(strict_types=1);

/** @template T */
interface Box
{
    /** @return T */
    public function get(): mixed;
}

/** @psalm-assert Box<int> $box */
function assert_int_box(Box $box): void
{
}

/** @psalm-assert-if-true Box<int> $box */
function is_int_box(Box $box): bool
{
    return $box->get() !== null;
}

/** @param Box<int|string> $box */
function asserted(Box $box): int
{
    assert_int_box($box);

    return $box->get();
}

/** @param Box<int|string> $box */
function checked(Box $box): int
{
    if (is_int_box($box)) {
        return $box->get();
    }

    return 0;
}
