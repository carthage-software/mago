<?php

declare(strict_types=1);

class ParentSignatureBase
{
}

class ParentSignatureMiddle extends ParentSignatureBase
{
    public static function make(): parent
    {
        return new ParentSignatureBase();
    }

    public static function eat(parent $value): void
    {
        echo $value::class;
    }

    public function take(parent $value): void
    {
        echo $value::class;
    }
}

final class ParentSignatureLeaf extends ParentSignatureMiddle
{
}

/**
 * @param callable(ParentSignatureBase): void $callback
 */
function parent_signature_feed(callable $callback): void
{
    $callback(new ParentSignatureBase());
}

function parent_in_inherited_method_signature(ParentSignatureLeaf $leaf): ParentSignatureBase
{
    ParentSignatureLeaf::eat(new ParentSignatureBase());
    $leaf->take(new ParentSignatureBase());
    parent_signature_feed(ParentSignatureLeaf::eat(...));

    return ParentSignatureLeaf::make();
}
