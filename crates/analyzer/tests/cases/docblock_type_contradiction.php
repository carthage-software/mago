<?php

declare(strict_types=1);

namespace Fixture;

use InvalidArgumentException;

final class Session {}

function describe(mixed $value): string
{
    return get_debug_type($value);
}

/**
 * @param array{session?: Session, limit?: positive-int} $options
 *
 * @throws InvalidArgumentException
 */
function shape_runtime_checks(array $options): void
{
    // @mago-expect analysis:docblock-type-contradiction,redundant-condition-given-docblock-type
    if (isset($options['session']) && !$options['session'] instanceof Session) {
        throw new InvalidArgumentException(describe($options['session']));
    }

    // @mago-expect analysis:docblock-type-contradiction,redundant-condition-given-docblock-type,redundant-condition-given-docblock-type
    if (isset($options['limit']) && $options['limit'] < 1) {
        throw new InvalidArgumentException('limit');
    }
}

/**
 * @no-named-arguments
 *
 * @throws InvalidArgumentException
 */
function variadic_runtime_check(string ...$values): int
{
    // @mago-expect analysis:docblock-type-contradiction,redundant-condition-given-docblock-type
    if (!array_is_list($values)) {
        throw new InvalidArgumentException('Named arguments are not supported.');
    }

    return count($values);
}

/**
 * @param string $value
 */
function docblock_repeats_native_type(string $value): void
{
    // @mago-expect analysis:impossible-condition,redundant-type-comparison
    if (!is_string($value)) {
        echo 'never';
    }
}

function native_type(int $value): void
{
    // @mago-expect analysis:impossible-condition,impossible-type-comparison
    if (is_string($value)) {
        echo 'never';
    }
}

/**
 * @param 'a'|'b' $value
 */
function flow_narrowing(string $value): void
{
    // @mago-expect analysis:impossible-condition,redundant-comparison,redundant-logical-operation
    if ($value === 'a' && $value === 'b') {
        echo 'never';
    }
}

final class Untyped
{
    /** @var non-empty-string */
    public $name = 'default';
}

function untyped_property(Untyped $object): string
{
    // @mago-expect analysis:docblock-type-contradiction,redundant-condition-given-docblock-type
    if ($object->name === '') {
        return 'empty';
    }

    // @mago-expect analysis:redundant-condition-given-docblock-type
    return $object->name ?? 'none';
}

/**
 * @return positive-int
 */
function positive(): int
{
    return 1;
}

function docblock_return(): void
{
    // @mago-expect analysis:docblock-type-contradiction,redundant-condition-given-docblock-type
    if (positive() < 1) {
        echo 'never';
    }
}

function builtin_return(string $value): void
{
    // @mago-expect analysis:impossible-condition,redundant-comparison
    if (strlen($value) < 0) {
        echo 'never';
    }
}

/**
 * @param list<int> $values
 */
function types_after_the_check_stay_precise(array $values): int
{
    // @mago-expect analysis:docblock-type-contradiction,redundant-condition-given-docblock-type
    if (!array_is_list($values)) {
        echo 'not a list';
    }

    return array_sum($values);
}

function var_annotation(mixed $value): void
{
    // @mago-expect analysis:docblock-type-contradiction,docblock-type-contradiction
    /** @var int $value */
    if (is_string($value)) {
        echo 'never';
    }
}

/**
 * @param array{session: ?Session} $options
 *
 * @throws InvalidArgumentException
 */
function required_nullable_key(array $options): void
{
    // @mago-expect analysis:docblock-type-contradiction,redundant-condition-given-docblock-type
    if (isset($options['session']) && !$options['session'] instanceof Session) {
        // @mago-expect analysis:docblock-type-contradiction
        throw new InvalidArgumentException(describe($options['session']));
    }
}
