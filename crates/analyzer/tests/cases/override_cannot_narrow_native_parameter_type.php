<?php

/** @implements ArrayAccess<int, string> */
final class Strings implements ArrayAccess
{
    public function offsetExists(mixed $offset): bool
    {
        return true;
    }

    // @mago-expect analysis:incompatible-parameter-type
    public function offsetGet(int $offset): mixed
    {
        return '';
    }

    public function offsetSet(mixed $offset, mixed $value): void
    {
    }

    public function offsetUnset(mixed $offset): void
    {
    }
}

/** @extends SplObjectStorage<object, mixed> */
final class Narrowed extends SplObjectStorage
{
    // @mago-expect analysis:incompatible-parameter-type
    public function attach(stdClass $object, mixed $info = null): void
    {
    }
}

/** @extends SplObjectStorage<object, mixed> */
final class Kept extends SplObjectStorage
{
    public function attach(object $object, mixed $info = null): void
    {
    }
}

/** @template T */
class Generic
{
    /** @param T $value */
    public function set(mixed $value): void
    {
    }
}

/** @extends Generic<int> */
final class Ints extends Generic
{
    // @mago-expect analysis:incompatible-parameter-type
    public function set(int $value): void
    {
    }
}

final class Locked extends SplFileObject
{
    public function flock(int $operation, mixed &$wouldBlock = null): bool
    {
        return true;
    }
}
