<?php

declare(strict_types=1);

final class StaticTemplatedMixinBuilder
{
    public function read(): int
    {
        return 1;
    }
}

/**
 * @template T
 *
 * @mixin T
 */
final class StaticTemplatedMixinHost
{
    /**
     * @param list<mixed> $arguments
     */
    public static function __callStatic(string $name, array $arguments): mixed
    {
        return $name === '' ? $arguments : null;
    }
}

/** @param StaticTemplatedMixinHost<StaticTemplatedMixinBuilder> $host */
function static_templated_mixin_via_get_class(StaticTemplatedMixinHost $host): int
{
    $class = get_class($host);

    return $class::read();
}

/** @param StaticTemplatedMixinHost<StaticTemplatedMixinBuilder> $host */
function static_templated_mixin_via_object(StaticTemplatedMixinHost $host): int
{
    return $host::read();
}

/**
 * @template T of StaticTemplatedMixinHost<StaticTemplatedMixinBuilder>
 *
 * @param T $host
 */
function static_templated_mixin_via_template(StaticTemplatedMixinHost $host): int
{
    return $host::read();
}

/** @param class-string<StaticTemplatedMixinHost<StaticTemplatedMixinBuilder>> $class */
function static_templated_mixin_via_class_string(string $class): int
{
    return $class::read();
}
