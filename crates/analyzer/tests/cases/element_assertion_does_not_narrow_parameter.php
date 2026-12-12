<?php

declare(strict_types=1);

final class ElementAssertions
{
    /**
     * @param array<array-key, mixed> $values
     *
     * @psalm-assert string $values[0]
     *
     * @throws InvalidArgumentException
     */
    public static function firstIsString(array $values): void
    {
        if (!is_string($values[0] ?? null)) {
            throw new InvalidArgumentException('first value must be a string');
        }
    }

    /**
     * @psalm-assert string $value the value to check
     *
     * @throws InvalidArgumentException
     */
    public static function isString(mixed $value): void
    {
        if (!is_string($value)) {
            throw new InvalidArgumentException('value must be a string');
        }
    }
}

/**
 * @param array<array-key, mixed> $values
 *
 * @throws InvalidArgumentException
 */
function element_assertion_keeps_array(array $values): int
{
    ElementAssertions::firstIsString($values);

    return count($values);
}

/**
 * @throws InvalidArgumentException
 */
function described_assertion_still_narrows(mixed $value): string
{
    ElementAssertions::isString($value);

    return $value;
}
