<?php

declare(strict_types=1);

final class InheritedStaticMethodUser {}

/**
 * @template E of object
 */
abstract class InheritedStaticMethodBase
{
    /**
     * @return list<E>
     */
    public static function all(): array
    {
        return [];
    }
}

/**
 * @template T of object
 *
 * @extends InheritedStaticMethodBase<T>
 */
abstract class InheritedStaticMethodChild extends InheritedStaticMethodBase {}

/**
 * @param InheritedStaticMethodChild<InheritedStaticMethodUser> $child
 *
 * @return list<InheritedStaticMethodUser>
 */
function inherited_static_method_through_object(InheritedStaticMethodChild $child): array
{
    return $child->all();
}

/**
 * @param class-string<InheritedStaticMethodChild<InheritedStaticMethodUser>> $class
 *
 * @return list<InheritedStaticMethodUser>
 */
function inherited_static_method_through_class_string(string $class): array
{
    return $class::all();
}
