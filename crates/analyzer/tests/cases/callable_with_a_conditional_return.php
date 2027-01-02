<?php

declare(strict_types=1);

/**
 * @return ($other is null ? int : bool)
 */
function length_or_equal(string $value, ?string $other = null): int|bool
{
    return $other === null ? strlen($value) : $value === $other;
}

final class LengthOrEqual
{
    /**
     * @return ($other is null ? int : bool)
     */
    public function get(string $value, ?string $other = null): int|bool
    {
        return length_or_equal($value, $other);
    }

    /**
     * @return ($other is null ? int : bool)
     */
    public static function of(string $value, ?string $other = null): int|bool
    {
        return length_or_equal($value, $other);
    }
}

/**
 * @param callable(string): int $callback
 */
function takes_a_length(callable $callback): int
{
    return $callback('a');
}

/**
 * @param callable(string, string): bool $callback
 */
function takes_an_equality(callable $callback): bool
{
    return $callback('a', 'b');
}

/**
 * @param callable(string, string=): int $callback
 */
function may_pass_the_other(callable $callback): int
{
    return $callback('a');
}

/**
 * @param list<string> $versions
 *
 * @return list<string>
 */
function sort_versions(array $versions): array
{
    usort($versions, version_compare(...));

    return $versions;
}

/**
 * @return callable(string, string): int
 */
function named_version_compare(): callable
{
    return 'version_compare';
}

/**
 * @return callable(string, string, '<'): bool
 */
function version_compare_with_an_operator(): callable
{
    return version_compare(...);
}

takes_a_length(length_or_equal(...));
takes_a_length(LengthOrEqual::of(...));
takes_a_length(new LengthOrEqual()->get(...));
takes_an_equality(length_or_equal(...));
takes_an_equality(LengthOrEqual::of(...));

// @mago-expect analysis:invalid-argument
takes_a_length(length_or_null(...));
// @mago-expect analysis:invalid-argument
may_pass_the_other(length_or_equal(...));

function length_or_null(string $value): ?int
{
    return $value === '' ? null : strlen($value);
}
