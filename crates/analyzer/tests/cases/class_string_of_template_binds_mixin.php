<?php

declare(strict_types=1);

final class MixinBuilder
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
final class MixinHost
{
    /** @var T|null */
    public mixed $value = null;

    /**
     * @param list<mixed> $args
     */
    public static function __callStatic(string $name, array $args): mixed
    {
        return $name . count($args);
    }
}

/**
 * @template T of MixinHost<MixinBuilder>
 *
 * @param class-string<T> $class
 */
function mixin_via_class_string(string $class): int
{
    return $class::read();
}
