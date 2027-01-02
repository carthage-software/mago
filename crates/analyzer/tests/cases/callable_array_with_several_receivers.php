<?php

declare(strict_types=1);

class FirstReceiver
{
    public static function make(): bool
    {
        return true;
    }

    public function count(int $n): int
    {
        return $n;
    }

    public function only_here(): bool
    {
        return true;
    }
}

class SecondReceiver
{
    public static function make(): int
    {
        return 1;
    }

    public function count(int $n): string
    {
        return (string) $n;
    }
}

function object_receivers(FirstReceiver|SecondReceiver $object): void
{
    \Mago\confirm(call_user_func([$object, 'make']), 'bool|int');
    \Mago\confirm([$object, 'make'](), 'bool|int');
    \Mago\confirm([$object, 'count'](1), 'int|string');
    \Mago\confirm(array_map([$object, 'count'], [1, 2]), 'non-empty-list<int|string>');
}

/** @param class-string<FirstReceiver>|class-string<SecondReceiver> $class */
function class_receivers(string $class): void
{
    \Mago\confirm(call_user_func([$class, 'make']), 'bool|int');
    \Mago\confirm([$class, 'make'](), 'bool|int');
}

/**
 * @template T of FirstReceiver|SecondReceiver
 *
 * @param class-string<T> $class
 * @param T $object
 */
function template_receivers(string $class, object $object): void
{
    \Mago\confirm(call_user_func([$class, 'make']), 'bool|int');
    \Mago\confirm(call_user_func([$object, 'make']), 'bool|int');
}

/** @mago-expect analysis:less-specific-nested-argument-type */
function method_of_one_receiver(FirstReceiver|SecondReceiver $object): void
{
    call_user_func([$object, 'only_here']);
}

/** @mago-expect analysis:less-specific-nested-argument-type */
function receiver_that_may_be_null(?FirstReceiver $object): void
{
    call_user_func([$object, 'make']);
}
