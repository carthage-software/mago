<?php

trait ValidTrait
{
    protected $untyped;
    protected float $float = 1;
    protected iterable $items = [];
}

final class ValidUser
{
    use ValidTrait;

    protected $untyped = null;
    protected float $float = 1.0;
    protected \Traversable|array $items = [];
}

trait SelfTrait
{
    protected ?self $self = null;
}

final class SelfUser
{
    use SelfTrait;

    // @mago-expect analysis:incompatible-property-type
    protected ?self $self = null;
}
