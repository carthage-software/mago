<?php

declare(strict_types=1);

final class ReadFailed extends RuntimeException {}

final class WriteRejected extends InvalidArgumentException {}

interface HasValue
{
    public int $value {
        /** @throws ReadFailed */
        get;
    }
}

final class Value implements HasValue
{
    public int $value {
        get => throw new ReadFailed();
    }
}

abstract class Base
{
    public int $count = 0 {
        /** @throws WriteRejected */
        set {
            if ($value < 0) {
                throw new WriteRejected();
            }

            $this->count = $value;
        }
    }
}

final class Child extends Base
{
    public int $count = 0 {
        set {
            if ($value > 10) {
                throw new WriteRejected();
            }

            $this->count = $value;
        }
    }
}

/**
 * @mago-expect analysis:unhandled-thrown-type
 */
function read_value(Value $value): int
{
    return $value->value;
}

/**
 * @throws ReadFailed
 */
function read_declared(Value $value): int
{
    return $value->value;
}

/**
 * @mago-expect analysis:unhandled-thrown-type
 */
function write_child(Child $child): void
{
    $child->count = 1;
}

/**
 * @throws WriteRejected
 */
function write_child_declared(Child $child): void
{
    $child->count = 1;
}
