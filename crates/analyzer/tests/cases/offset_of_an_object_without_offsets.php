<?php

declare(strict_types=1);

interface OpenContainer {}

final class ClosedContainer {}

enum PlainSuit
{
    case Hearts;
}

/** @implements ArrayAccess<string, int> */
enum SuitWithOffsets implements ArrayAccess
{
    case Hearts;

    public function offsetGet(mixed $offset): int
    {
        return strlen($offset);
    }

    public function offsetSet(mixed $offset, mixed $value): void {}

    public function offsetExists(mixed $offset): bool
    {
        return $offset !== '';
    }

    public function offsetUnset(mixed $offset): void {}
}

/** @mago-expect analysis:invalid-array-access(2) */
function read_what_a_subclass_may_have(OpenContainer $container): void
{
    \Mago\confirm($container['name'], 'mixed');
    \Mago\confirm($container['name'] ?? false, 'nonnull');
}

/**
 * @mago-expect analysis:invalid-array-access
 * @mago-expect analysis:possibly-false-array-access
 */
function read_what_a_subclass_or_nothing_may_have(OpenContainer|false $container): void
{
    \Mago\confirm($container['name'], 'mixed');
}

/** @mago-expect analysis:invalid-array-access(2) */
function read_what_no_subclass_can_have(ClosedContainer $container, PlainSuit $suit): void
{
    \Mago\confirm($container['name'], 'never');
    \Mago\confirm($suit['name'], 'never');
}

function read_an_enum_with_offsets(SuitWithOffsets $suit): void
{
    \Mago\confirm($suit['name'], 'int');
}
