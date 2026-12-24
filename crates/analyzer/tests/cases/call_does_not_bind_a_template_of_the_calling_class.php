<?php

declare(strict_types=1);

class CallingScopeModel
{
}

/**
 * @template TModel of CallingScopeModel
 */
class CallingScopeQuery
{
    /**
     * @template TReturn
     *
     * @param callable($this): TReturn $callback
     *
     * @return (TReturn is null ? $this : TReturn)
     */
    public function when(callable $callback): mixed
    {
        return $callback($this) ?? $this;
    }

    /**
     * @return TModel|null
     */
    public function first(): null|CallingScopeModel
    {
        return null;
    }
}

/**
 * @template TRow of CallingScopeModel
 */
abstract class CallingScopeRows
{
    /**
     * @return CallingScopeQuery<TRow>
     */
    abstract public function rows(): CallingScopeQuery;

    /**
     * @return CallingScopeQuery<TRow>
     */
    public function filtered(): CallingScopeQuery
    {
        return $this->rows()->when(static function (CallingScopeQuery $rows): null {
            return null;
        });
    }
}
