<?php

declare(strict_types=1);

abstract class InheritedStaticFactory
{
    final public function __construct() {}

    /**
     * @return static
     */
    abstract public static function make(): self;
}

class InheritedStaticConcrete extends InheritedStaticFactory
{
    public static function make(): self
    {
        return new static();
    }
}

final class InheritedStaticChild extends InheritedStaticConcrete
{
    public function onlyOnChild(): void {}
}

function inherited_static_return_survives_self_override(): void
{
    InheritedStaticChild::make()->onlyOnChild();
}

class InheritedNullableStaticParent
{
    final public function __construct() {}

    /**
     * @return static|null
     */
    public static function makeOrNull(): ?self
    {
        return null;
    }
}

class InheritedNullableStaticChild extends InheritedNullableStaticParent
{
    public static function makeOrNull(): ?self
    {
        return new static();
    }
}
