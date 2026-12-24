<?php

declare(strict_types=1);

trait ObjectShapeReadHasSelf
{
    public ?self $self = null;
}

class ObjectShapeReadParent
{
    use ObjectShapeReadHasSelf;

    public const ONE = 1;

    /** @var static|null */
    public $static = null;

    /** @var self::ONE */
    public int $constant = 1;
}

class ObjectShapeReadChild extends ObjectShapeReadParent
{
    public ?parent $parent = null;
}

/**
 * @param object{self: ?ObjectShapeReadParent, static: ?ObjectShapeReadChild, constant: 1, parent: ?ObjectShapeReadParent} $object
 */
function object_shape_read_takes_all(object $object): void
{
}

/**
 * @param object{self: ?ObjectShapeReadChild, static: ?ObjectShapeReadChild, constant: 1, parent: ?ObjectShapeReadParent} $object
 */
function object_shape_read_takes_child_self(object $object): void
{
}

function object_shape_reads_class_properties_like_access(): void
{
    object_shape_read_takes_all(new ObjectShapeReadChild());
    // @mago-expect analysis:less-specific-argument
    object_shape_read_takes_child_self(new ObjectShapeReadChild());
}
