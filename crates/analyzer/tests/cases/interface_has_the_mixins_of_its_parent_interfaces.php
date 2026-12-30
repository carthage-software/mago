<?php

declare(strict_types=1);

final class InterfaceMixinNear
{
    public function near(): int
    {
        return 1;
    }
}

final class InterfaceMixinFar
{
    public function far(): string
    {
        return '';
    }
}

/**
 * @mixin InterfaceMixinNear
 */
interface InterfaceMixinBase {}

/**
 * @mixin InterfaceMixinFar
 */
interface InterfaceMixinMiddle extends InterfaceMixinBase {}

interface InterfaceMixinChild extends InterfaceMixinMiddle {}

function interface_has_the_mixins_of_its_parent_interfaces(InterfaceMixinChild $child): string
{
    // @mago-expect analysis:possibly-non-existent-method(2)
    return $child->far() . $child->near();
}
