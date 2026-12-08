<?php

declare(strict_types=1);

/** @return Generator<int, int, mixed, void> */
function numbers(): Generator
{
    yield 1;
}

/**
 * @template T
 *
 * @param Generator<int, int, mixed, T> $generator
 *
 * @return T
 */
function result_of(Generator $generator): mixed
{
    return $generator->getReturn();
}

function take_nullable_int(?int $value): void
{
    echo $value ?? 0;
}

function direct(): void
{
    take_nullable_int(numbers()->getReturn());
}

function through_template(): void
{
    take_nullable_int(result_of(numbers()));
}

function through_first_class_callable(): void
{
    $read = numbers()->getReturn(...);
    take_nullable_int($read());
}
