<?php

declare(strict_types=1);

class UnionReceiverFirst
{
    public function run(int $value): int
    {
        return $value;
    }
}

class UnionReceiverSecond
{
    public function run(int $value): string
    {
        return (string) $value;
    }
}

/**
 * @return 1
 */
function union_receiver_arguments_once(UnionReceiverFirst|UnionReceiverSecond $receiver): int
{
    $i = 0;
    $receiver->run($i++);

    return $i;
}

/**
 * @param (callable(int): int)|(callable(int): string) $callback
 *
 * @return 1
 */
function union_callable_arguments_once(callable $callback): int
{
    $i = 0;
    $callback($i++);

    return $i;
}
