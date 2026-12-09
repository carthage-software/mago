<?php

declare(strict_types=1);

/**
 * @return DateTimeImmutable|null
 *
 * @ignore-nullable-return
 */
function some_date(): ?DateTimeImmutable
{
    return new DateTimeImmutable('2020-01-01');
}

/**
 * @return null
 *
 * @ignore-nullable-return
 */
function nothing()
{
    return null;
}

function name(): string
{
    return get_class(some_date());
}

function name_null(): string
{
    return get_class(nothing());
}

echo name();
