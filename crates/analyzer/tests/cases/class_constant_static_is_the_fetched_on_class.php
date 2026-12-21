<?php

declare(strict_types=1);

class ClassConstantStaticBase
{
    /** @var class-string<static> */
    // @mago-expect analysis:invalid-constant-value
    public const IMPL = ClassConstantStaticBase::class;
}

class ClassConstantStaticChild extends ClassConstantStaticBase
{
}

/**
 * @template T
 */
final class ClassConstantStaticBox
{
    /**
     * @param T $value
     */
    public function __construct(
        public mixed $value,
    ) {}
}

/**
 * @param ClassConstantStaticBox<class-string<ClassConstantStaticChild>> $_box
 */
function class_constant_static_wants_child(ClassConstantStaticBox $_box): void
{
}

function class_constant_static_fetch(ClassConstantStaticChild $child): void
{
    class_constant_static_wants_child(new ClassConstantStaticBox($child::IMPL));
    class_constant_static_wants_child(new ClassConstantStaticBox(ClassConstantStaticChild::IMPL));
}
