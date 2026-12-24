<?php

declare(strict_types=1);

/**
 * @template T
 */
final class StaticCallOnClassStringThroughGenericMixinBuilder
{
    /**
     * @return T
     *
     * @throws LogicException
     */
    public function read(): mixed
    {
        throw new LogicException();
    }
}

/**
 * @template X
 *
 * @mixin StaticCallOnClassStringThroughGenericMixinBuilder<X>
 */
final class StaticCallOnClassStringThroughGenericMixinHost
{
    /**
     * @param list<mixed> $arguments
     *
     * @throws LogicException
     */
    public static function __callStatic(string $name, array $arguments): mixed
    {
        throw new LogicException();
    }
}

/**
 * @param class-string<StaticCallOnClassStringThroughGenericMixinHost<int>> $class
 *
 * @throws LogicException
 */
function static_call_on_class_string_through_generic_mixin(string $class): int
{
    return $class::read();
}
