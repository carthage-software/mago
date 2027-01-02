<?php

declare(strict_types=1);

final class MagicInstance
{
    /** @param list<mixed> $arguments */
    public function __call(string $name, array $arguments): string
    {
        return $name . count($arguments);
    }
}

final class MagicStatic
{
    /** @param list<mixed> $arguments */
    public static function __callStatic(string $name, array $arguments): string
    {
        return $name . count($arguments);
    }
}

function magic_take(callable $callback): void
{
    $callback();
}

/** @param class-string<MagicStatic> $class */
function magic_callables(MagicInstance $object, string $class): void
{
    magic_take([$object, 'anything']);
    magic_take([MagicStatic::class, 'anything']);
    magic_take([$class, 'anything']);
    magic_take('MagicStatic::anything');
}

function magic_calls(MagicInstance $object): void
{
    $instance = [$object, 'anything'];
    $instance();

    $static = [MagicStatic::class, 'anything'];
    $static();

    $name = 'MagicStatic::anything';
    $name();
}

function magic_guard(): void
{
    $name = 'MagicStatic::anything';
    // @mago-expect analysis:redundant-type-comparison
    if (is_callable($name)) {
        magic_take($name);
    }
}

/** @param class-string<MagicInstance> $class */
function magic_of_the_other_kind(MagicStatic $object, string $class): void
{
    magic_take([$object, 'anything']); // @mago-expect analysis:less-specific-nested-argument-type
    magic_take([$class, 'anything']); // @mago-expect analysis:less-specific-nested-argument-type
    magic_take([MagicInstance::class, 'anything']); // @mago-expect analysis:possibly-invalid-argument
}
