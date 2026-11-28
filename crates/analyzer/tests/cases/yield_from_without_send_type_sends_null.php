<?php

declare(strict_types=1);

/** @return Generator<int, string, ?int, void> */
function yield_from_send_inner(): Generator
{
    $x = yield 'a';
    echo $x ?? 0;
}

/** @return Generator<int, string, int, void> */
function yield_from_send_strict_inner(): Generator
{
    $x = yield 'a';
    echo $x + 1;
}

/** @return iterable<int, string> */
function yield_from_send_as_iterable(): iterable
{
    yield from yield_from_send_inner();
}

/** @return Iterator<int, string> */
function yield_from_send_as_iterator(): Iterator
{
    yield from yield_from_send_inner();
}

/** @return Generator<int, string> */
function yield_from_send_two_arguments(): Generator
{
    yield from yield_from_send_inner();
}

function yield_from_send_untyped()
{
    yield from yield_from_send_inner();
}

/** @return Generator<int, string> */
function yield_from_send_to_strict(): Generator
{
    yield from yield_from_send_strict_inner();
}

/** @return Generator<int, string, string, void> */
function yield_from_send_wrong_type(): Generator
{
    yield from yield_from_send_inner();
}
