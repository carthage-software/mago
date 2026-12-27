<?php

declare(strict_types=1);

namespace StaticClosureAndCallableObjectTypes;

/** @param static-closure(int): string $callback */
function takes_static(\Closure $callback): string
{
    \Mago\confirm($callback, '(static-closure(int): string)');

    return $callback(1);
}

/** @param static-pure-closure(int): string $callback */
function takes_static_pure(\Closure $callback): string
{
    return takes_static($callback);
}

/** @param static-closure $callback */
function takes_any_static(\Closure $callback): void
{
    $callback();
}

final class Formatter
{
    public function format(int $number): string
    {
        return "{$number}";
    }

    public static function pad(int $number): string
    {
        return "0{$number}";
    }

    public function run(): void
    {
        takes_static(static fn(int $number): string => "{$number}");
        takes_static(static function (int $number): string {
            return "{$number}";
        });
        takes_static_pure(static fn(int $number): string => "{$number}");
        takes_any_static(self::pad(...));
        takes_any_static(strrev(...));

        takes_static(fn(int $number): string => "{$number}"); // @mago-expect analysis:invalid-argument
        takes_static($this->format(...)); // @mago-expect analysis:possibly-invalid-argument
        takes_static(static fn(string $number): string => $number); // @mago-expect analysis:invalid-argument
    }
}

final class Invokable
{
    public function __invoke(int $number): string
    {
        return "{$number}";
    }
}

final class OtherInvokable
{
    public function __invoke(string $text): int
    {
        return strlen($text);
    }
}

final class NotInvokable {}

/** @param callable-object(int): string $callback */
function takes_callable_object(object $callback): string
{
    \Mago\confirm($callback(1), 'string');

    return $callback(1);
}

/** @param object&callable(int): string $callback */
function takes_object_and_callable(object $callback): string
{
    return takes_callable_object($callback);
}

/** @param object&callable $callback */
function takes_any_callable_object(object $callback): void
{
    \Mago\confirm($callback, "has-method<'__invoke'>");
}

takes_callable_object(new Invokable());
takes_callable_object(static fn(int $number): string => "{$number}");
takes_callable_object(new OtherInvokable()); // @mago-expect analysis:possibly-invalid-argument
takes_callable_object(new NotInvokable()); // @mago-expect analysis:invalid-argument
takes_callable_object('strrev'); // @mago-expect analysis:invalid-argument
takes_object_and_callable(new Invokable());
takes_object_and_callable(new NotInvokable()); // @mago-expect analysis:invalid-argument
takes_any_callable_object(new Invokable());
takes_any_callable_object(static fn(): int => 1);
takes_any_callable_object(new NotInvokable()); // @mago-expect analysis:invalid-argument
