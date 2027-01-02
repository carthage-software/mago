<?php

declare(strict_types=1);

/** @return non-empty-list<UnitEnum> */
function cases_of(UnitEnum $case): array
{
    return $case->cases();
}

/**
 * @template T of BackedEnum
 *
 * @param T $case
 *
 * @return non-empty-list<T>
 */
function cases_of_template(BackedEnum $case): array
{
    return $case->cases();
}
