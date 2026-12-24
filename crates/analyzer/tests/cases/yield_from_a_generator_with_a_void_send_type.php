<?php

declare(strict_types=1);

/** @return Generator<int, int, void, void> */
function yield_from_void_send_inner(): Generator
{
    yield 1;
}

/** @return Generator<int, int> */
function yield_from_void_send_outer(): Generator
{
    yield from yield_from_void_send_inner();
    yield from yield_from_void_send_inner();
}

/** @return Generator<int, int, string, void> */
function yield_from_void_send_with_string(): Generator
{
    yield from yield_from_void_send_inner();
}
