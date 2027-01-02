<?php

declare(strict_types=1);

function takes_callable(callable $value): void
{
    echo get_debug_type($value), ' ';
}

function takes_closure(Closure $value): void
{
    echo get_debug_type($value), ' ';
}

/**
 * @param callable(int): int $value
 */
function takes_one(callable $value): int
{
    return $value(1);
}

function builtin_closure(): Closure
{
    return time(...);
}

/**
 * @param ArrayObject<int, int> $values
 */
function builtin_without_parameters_is_callable(Exception $exception, ArrayObject $values): void
{
    takes_callable('time');
    takes_callable(time(...));
    takes_callable([$exception, 'getMessage']);
    takes_callable($exception->getMessage(...));
    takes_closure($values->count(...));
    takes_closure(builtin_closure());
    takes_closure(Closure::fromCallable('time'));
    echo call_user_func([$exception, 'getMessage']), ' ';
    echo call_user_func($values->count(...)), "\n";
}

function one_argument_is_too_many(): void
{
    // @mago-expect analysis:invalid-argument
    takes_one(time(...));
    // @mago-expect analysis:possibly-invalid-argument
    takes_one('time');
}

builtin_without_parameters_is_callable(new Exception('message'), new ArrayObject([1, 2]));
