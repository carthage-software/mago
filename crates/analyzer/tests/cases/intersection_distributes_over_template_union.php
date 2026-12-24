<?php

declare(strict_types=1);

interface DistributedBase
{
}

interface DistributedFirst extends DistributedBase
{
    public function first(): void;
}

interface DistributedSecond extends DistributedBase
{
}

interface DistributedTagger
{
    /**
     * @template T of object
     *
     * @param T $value
     *
     * @return DistributedBase&T
     */
    public function tag(object $value): object;
}

/**
 * @return (DistributedBase&DistributedFirst)|(DistributedBase&DistributedSecond)
 */
function distributed_union(DistributedTagger $tagger, DistributedFirst|DistributedSecond $value): object
{
    return $tagger->tag($value);
}

function distributed_call(DistributedTagger $tagger, DistributedFirst|DistributedSecond $value): void
{
    // @mago-expect analysis:non-existent-method
    $tagger->tag($value)->first();
}
