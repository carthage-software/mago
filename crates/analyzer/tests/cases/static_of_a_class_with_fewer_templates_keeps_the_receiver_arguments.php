<?php

declare(strict_types=1);

/**
 * @template TRelated
 * @template TDeclaring
 * @template TResult
 */
class FewerTemplatesRelation
{
    /**
     * @return static
     */
    public function cloned(): static
    {
        return clone $this;
    }

    /**
     * @return TRelated
     */
    public function related(): mixed
    {
        return null;
    }
}

/**
 * @template TRelated
 * @template TDeclaring
 *
 * @extends FewerTemplatesRelation<TRelated, TDeclaring, list<TRelated>>
 */
class FewerTemplatesHasMany extends FewerTemplatesRelation
{
}

/**
 * @param FewerTemplatesHasMany<stdClass, DateTime> $relation
 */
function fewer_templates_static(FewerTemplatesHasMany $relation): stdClass
{
    return $relation->cloned()->related();
}
