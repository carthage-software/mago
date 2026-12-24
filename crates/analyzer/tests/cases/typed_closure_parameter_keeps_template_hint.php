<?php

declare(strict_types=1);

class TemplateHintModel {}

/**
 * @template TModel of TemplateHintModel
 */
class TemplateHintQuery
{
    /**
     * @param TModel $model
     */
    public function __construct(
        public TemplateHintModel $model,
    ) {}

    /**
     * @template TReturn
     *
     * @param callable($this): TReturn $callback
     *
     * @return TReturn
     */
    public function pipe(callable $callback): mixed
    {
        return $callback($this);
    }

    /**
     * @return $this
     */
    public function same(): static
    {
        return $this;
    }
}

/**
 * @template TRow of TemplateHintModel
 */
abstract class TemplateHintRows
{
    /**
     * @template TQuery of TemplateHintQuery<TRow>
     *
     * @param TQuery $rows
     *
     * @return TQuery
     */
    public function typedParameterAndReturn(TemplateHintQuery $rows): TemplateHintQuery
    {
        return $rows->pipe(static fn(TemplateHintQuery $query): TemplateHintQuery => $query->same());
    }

    /**
     * @template TQuery of TemplateHintQuery<TRow>
     *
     * @param TQuery $rows
     *
     * @return TQuery
     */
    public function typedParameter(TemplateHintQuery $rows): TemplateHintQuery
    {
        return $rows->pipe(static function (TemplateHintQuery $query) {
            return $query;
        });
    }
}
