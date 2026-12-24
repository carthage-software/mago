<?php

final class IntHandler
{
    /** @param callable(int): void $cb */
    public function each(callable $cb): void
    {
        $cb(1);
    }
}

final class NullableIntHandler
{
    /** @param callable(int|null): void $cb */
    public function each(callable $cb): void
    {
        $cb(null);
    }
}

function handle(IntHandler|NullableIntHandler $handler): void
{
    $handler->each(function ($value): void {
        if ($value === null) {
            echo 'null';
        }
    });
}

function never_a_string(IntHandler|NullableIntHandler $handler): void
{
    $handler->each(function ($value): void {
        // @mago-expect analysis:impossible-type-comparison,impossible-condition
        if (is_string($value)) {
            echo 'never';
        }
    });
}
