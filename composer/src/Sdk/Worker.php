<?php

declare(strict_types=1);

namespace Mago\Sdk;

use Closure;
use Mago\Sdk\Analyzer\AfterAnalysisContext;
use Mago\Sdk\Analyzer\AfterFileAnalysisContext;
use Mago\Sdk\Analyzer\AssertionProviderContext;
use Mago\Sdk\Analyzer\BeforeAnalysisContext;
use Mago\Sdk\Analyzer\CallableSignatureProvider;
use Mago\Sdk\Analyzer\CallableSignatureProviderContext;
use Mago\Sdk\Analyzer\ClassInitializerProvider;
use Mago\Sdk\Analyzer\ClassInitializerProviderContext;
use Mago\Sdk\Analyzer\ClassLikeTarget;
use Mago\Sdk\Analyzer\ClassTarget;
use Mago\Sdk\Analyzer\Codebase;
use Mago\Sdk\Analyzer\CodebaseScanContext;
use Mago\Sdk\Analyzer\CodebaseScanHook;
use Mago\Sdk\Analyzer\ExpressionThrowTypeProviderContext;
use Mago\Sdk\Analyzer\FileAnalysis;
use Mago\Sdk\Analyzer\FunctionAssertionProvider;
use Mago\Sdk\Analyzer\FunctionReturnTypeProvider;
use Mago\Sdk\Analyzer\FunctionTarget;
use Mago\Sdk\Analyzer\FunctionThrowTypeProvider;
use Mago\Sdk\Analyzer\InitializationContext;
use Mago\Sdk\Analyzer\InvocationKind;
use Mago\Sdk\Analyzer\IssueFilterContext;
use Mago\Sdk\Analyzer\IssueFilterDecision;
use Mago\Sdk\Analyzer\IssueFilterHook;
use Mago\Sdk\Analyzer\MethodAssertionProvider;
use Mago\Sdk\Analyzer\MethodReturnTypeProvider;
use Mago\Sdk\Analyzer\MethodTarget;
use Mago\Sdk\Analyzer\MethodThrowTypeProvider;
use Mago\Sdk\Analyzer\NodeAnalysisContext;
use Mago\Sdk\Analyzer\PluginRegistry as AnalyzerPluginRegistry;
use Mago\Sdk\Analyzer\ProjectAnalysis;
use Mago\Sdk\Analyzer\PropertyInitializationProvider;
use Mago\Sdk\Analyzer\PropertyInitializationProviderContext;
use Mago\Sdk\Analyzer\PropertyTarget;
use Mago\Sdk\Analyzer\PropertyTypeProvider;
use Mago\Sdk\Analyzer\PropertyTypeProviderContext;
use Mago\Sdk\Analyzer\ReturnTypeProviderContext;
use Mago\Sdk\Analyzer\TargetedAnalysisHook;
use Mago\Sdk\Analyzer\TargetedProvider;
use Mago\Sdk\Analyzer\ThrowTypeProviderContext;
use Mago\Sdk\Analyzer\TypeComparator;
use Mago\Sdk\Exception\CancelledException;
use Mago\Sdk\Exception\InvalidArgumentException;
use Mago\Sdk\Exception\ProtocolException;
use Mago\Sdk\Internal\Analyzer\DefinitionName;
use Mago\Sdk\Internal\Analyzer\MetadataCache;
use Mago\Sdk\Internal\Analyzer\Protocol as AnalyzerProtocol;
use Mago\Sdk\Internal\Analyzer\RegisteredExpressionThrowTypeProvider;
use Mago\Sdk\Internal\Analyzer\RegisteredPlugin;
use Mago\Sdk\Internal\Analyzer\RegisteredTargetedCallback;
use Mago\Sdk\Internal\Analyzer\ReportedIssue;
use Mago\Sdk\Internal\HostClient;
use Mago\Sdk\Internal\Io\InputTransport;
use Mago\Sdk\Internal\Io\ResourceReader;
use Mago\Sdk\Internal\Io\ResourceWriter;
use Mago\Sdk\Internal\Linter\Protocol as LinterProtocol;
use Mago\Sdk\Internal\Linter\RegisteredRule;
use Mago\Sdk\Internal\Protocol\Frame;
use Mago\Sdk\Internal\Protocol\FrameCodec;
use Mago\Sdk\Internal\Protocol\FrameKind;
use Mago\Sdk\Internal\Protocol\PayloadReader;
use Mago\Sdk\Internal\SignalCancellationToken;
use Mago\Sdk\Internal\Worker\Protocol as WorkerProtocol;
use Mago\Sdk\Linter\LintContext;
use Mago\Sdk\Syntax\NodeKind;
use Revolt\EventLoop;
use Throwable;

use function array_key_exists;
use function array_values;
use function count;
use function defined;
use function fclose;
use function fwrite;
use function in_array;
use function is_array;
use function ob_end_flush;
use function ob_get_level;
use function ob_start;
use function str_contains;
use function strncmp;
use function strtolower;

use const STDERR;
use const STDIN;
use const STDOUT;

/**
 * Persistent worker process serving one or more Mago extensions.
 *
 * @api
 * @mago-expect lint:cyclomatic-complexity
 * @mago-expect lint:kan-defect
 * @mago-expect lint:too-many-methods
 * @mago-expect lint:too-many-properties
 */
final class Worker
{
    /**
     * @var non-empty-list<Extension>
     */
    private readonly array $extensions;

    /**
     * @var list<RegisteredRule>
     */
    private readonly array $rules;

    /** @var list<RegisteredPlugin> */
    private array $analyzerPlugins = [];

    /** @var list<int<0, max>> */
    private readonly array $workerReducerIndices;

    /** @var list<RegisteredTargetedCallback<FunctionReturnTypeProvider, FunctionTarget>> */
    private array $functionReturnTypeProviders = [];

    /** @var list<RegisteredTargetedCallback<MethodReturnTypeProvider, MethodTarget>> */
    private array $methodReturnTypeProviders = [];

    /** @var list<RegisteredTargetedCallback<FunctionThrowTypeProvider, FunctionTarget>> */
    private array $functionThrowTypeProviders = [];

    /** @var list<RegisteredTargetedCallback<MethodThrowTypeProvider, MethodTarget>> */
    private array $methodThrowTypeProviders = [];

    /** @var list<RegisteredExpressionThrowTypeProvider> */
    private array $expressionThrowTypeProviders = [];

    /** @var list<RegisteredTargetedCallback<FunctionAssertionProvider, FunctionTarget>> */
    private array $functionAssertionProviders = [];

    /** @var list<RegisteredTargetedCallback<MethodAssertionProvider, MethodTarget>> */
    private array $methodAssertionProviders = [];

    /** @var list<RegisteredTargetedCallback<PropertyTypeProvider, PropertyTarget>> */
    private array $propertyTypeProviders = [];

    /** @var list<RegisteredTargetedCallback<PropertyInitializationProvider, PropertyTarget>> */
    private array $propertyInitializationProviders = [];

    /** @var list<RegisteredTargetedCallback<ClassInitializerProvider, ClassTarget>> */
    private array $classInitializerProviders = [];

    /** @var list<RegisteredTargetedCallback<IssueFilterHook, string>> */
    private array $issueFilterHooks = [];

    /** @var list<RegisteredTargetedCallback<CodebaseScanHook, string>> */
    private array $codebaseScanHooks = [];

    /**
     * @var list<int<0, 65535>>
     */
    private array $activeRuleIndices = [];

    /**
     * @var array<string, list<RegisteredRule>>
     */
    private array $activeRulesByNodeKind = [];

    /**
     * @var list<NodeKind>
     */
    private array $nodeKinds = [];

    private PHPVersion $phpVersion;

    private bool $strictArithmetic = false;

    private ?MetadataCache $metadataCache = null;

    private bool $analyzerPluginsRegistered = false;

    public function __construct(Extension $extension, Extension ...$additionalExtensions)
    {
        $extensions = [$extension, ...array_values($additionalExtensions)];
        $extensionIdentifiers = [];
        $ruleCodes = [];
        $rules = [];
        $pluginSelectors = [];
        $workerReducerIndices = [];
        foreach ($extensions as $extensionIndex => $registeredExtension) {
            $normalizedExtensionIdentifier = strtolower($registeredExtension->identifier);
            if (array_key_exists($normalizedExtensionIdentifier, $extensionIdentifiers)) {
                throw new InvalidArgumentException(
                    "Extension `{$registeredExtension->identifier}` is registered more than once.",
                );
            }

            $extensionIdentifiers[$normalizedExtensionIdentifier] = true;
            if ($registeredExtension->workerReducer !== null) {
                $workerReducerIndices[] = $extensionIndex;
            }

            foreach ($registeredExtension->linterRules as $rule) {
                $definition = $rule->getDefinition();
                if (array_key_exists($definition->code, $ruleCodes)) {
                    throw new InvalidArgumentException(
                        "Linter rule `{$definition->code}` is registered by more than one extension.",
                    );
                }

                $ruleCodes[$definition->code] = true;
                $ruleIndex = count($rules);
                if ($ruleIndex > 65_535) {
                    throw new InvalidArgumentException('A worker cannot register more than 65,536 linter rules.');
                }

                $rules[] = new RegisteredRule($ruleIndex, $rule, $definition);
            }

            foreach ($registeredExtension->analyzerPlugins as $plugin) {
                $definition = $plugin->getDefinition();
                foreach ([$definition->identifier, ...$definition->aliases] as $selector) {
                    $normalizedSelector = strtolower($selector);
                    if (array_key_exists($normalizedSelector, $pluginSelectors)) {
                        $first = $pluginSelectors[$normalizedSelector];
                        throw new InvalidArgumentException(
                            "Analyzer plugin selector `{$selector}` is shared by plugins `{$first}` and `{$definition->identifier}`.",
                        );
                    }

                    $pluginSelectors[$normalizedSelector] = $definition->identifier;
                }
            }
        }

        $this->extensions = $extensions;
        $this->rules = $rules;
        $this->workerReducerIndices = $workerReducerIndices;
    }

    /**
     * Runs each analyzer plugin's `register()` and indexes its providers and hooks.
     *
     * It runs on the first analyzer request, so workers that serve only linter
     * requests skip it.
     *
     * @mago-expect lint:halstead
     */
    private function registerAnalyzerPlugins(): void
    {
        $registeredPlugins = [];
        $functionProviders = [];
        $methodProviders = [];
        $functionThrowTypeProviders = [];
        $methodThrowTypeProviders = [];
        $expressionThrowTypeProviders = [];
        $functionAssertionProviders = [];
        $methodAssertionProviders = [];
        $propertyProviders = [];
        $propertyInitializationProviders = [];
        $classInitializerProviders = [];
        $issueFilterHooks = [];
        $codebaseScanHooks = [];
        $nodeAnalysisHooks = [];
        $methodCallAnalysisHooks = [];
        $classLikeAnalysisHooks = [];
        foreach ($this->extensions as $registeredExtension) {
            foreach ($registeredExtension->analyzerPlugins as $plugin) {
                $definition = $plugin->getDefinition();
                $registry = new AnalyzerPluginRegistry();
                try {
                    $plugin->register($registry);
                } catch (Throwable $throwable) {
                    throw new ProtocolException(
                        "Analyzer plugin `{$definition->identifier}` failed to register: {$throwable->getMessage()}",
                        0,
                        $throwable,
                    );
                }
                $registeredFunctionProviders = self::registerTargetedCallbacks(
                    $registry->getFunctionReturnTypeProviders(),
                    $functionProviders,
                    $definition->identifier,
                    'function return-type provider',
                );
                $registeredMethodProviders = self::registerTargetedCallbacks(
                    $registry->getMethodReturnTypeProviders(),
                    $methodProviders,
                    $definition->identifier,
                    'method return-type provider',
                );
                $registeredFunctionThrowTypeProviders = self::registerTargetedCallbacks(
                    $registry->getFunctionThrowTypeProviders(),
                    $functionThrowTypeProviders,
                    $definition->identifier,
                    'function throw-type provider',
                );
                $registeredMethodThrowTypeProviders = self::registerTargetedCallbacks(
                    $registry->getMethodThrowTypeProviders(),
                    $methodThrowTypeProviders,
                    $definition->identifier,
                    'method throw-type provider',
                );
                $registeredExpressionThrowTypeProviders = [];
                foreach ($registry->getExpressionThrowTypeProviders() as $provider) {
                    $providerIndex = count($expressionThrowTypeProviders);
                    if ($providerIndex > 65_535) {
                        throw new InvalidArgumentException(
                            'A worker cannot register more than 65,536 analyzer expression throw-type providers.',
                        );
                    }

                    $registeredProvider = new RegisteredExpressionThrowTypeProvider(
                        $providerIndex,
                        $definition->identifier,
                        $provider,
                    );
                    $expressionThrowTypeProviders[] = $registeredProvider;
                    $registeredExpressionThrowTypeProviders[] = $registeredProvider;
                }
                $registeredFunctionAssertionProviders = self::registerTargetedCallbacks(
                    $registry->getFunctionAssertionProviders(),
                    $functionAssertionProviders,
                    $definition->identifier,
                    'function assertion provider',
                );
                $registeredMethodAssertionProviders = self::registerTargetedCallbacks(
                    $registry->getMethodAssertionProviders(),
                    $methodAssertionProviders,
                    $definition->identifier,
                    'method assertion provider',
                );
                $registeredPropertyProviders = self::registerTargetedCallbacks(
                    $registry->getPropertyTypeProviders(),
                    $propertyProviders,
                    $definition->identifier,
                    'property type provider',
                );
                $registeredPropertyInitializationProviders = self::registerTargetedCallbacks(
                    $registry->getPropertyInitializationProviders(),
                    $propertyInitializationProviders,
                    $definition->identifier,
                    'property initialization provider',
                );
                $registeredClassInitializerProviders = self::registerTargetedCallbacks(
                    $registry->getClassInitializerProviders(),
                    $classInitializerProviders,
                    $definition->identifier,
                    'class initializer provider',
                );

                $registeredIssueFilterHooks = [];
                foreach ($registry->getIssueFilterHooks() as $hook) {
                    $codes = $hook->getCodes();
                    // @mago-expect analysis:redundant-condition-given-docblock-type,docblock-type-contradiction
                    if ($codes === []) {
                        throw new InvalidArgumentException(
                            "An issue-filter hook in `{$definition->identifier}` has no target codes.",
                        );
                    }
                    $seenCodes = [];
                    foreach ($codes as $code) {
                        if (array_key_exists($code, $seenCodes)) {
                            throw new InvalidArgumentException(
                                "An issue-filter hook in `{$definition->identifier}` targets issue code `{$code}` more than once.",
                            );
                        }
                        $seenCodes[$code] = true;
                    }

                    $hookIndex = count($issueFilterHooks);
                    if ($hookIndex > 65_535) {
                        throw new InvalidArgumentException(
                            'A worker cannot register more than 65,536 analyzer issue-filter hooks.',
                        );
                    }

                    $registeredHook = new RegisteredTargetedCallback(
                        $hookIndex,
                        $definition->identifier,
                        $hook,
                        $codes,
                    );
                    $issueFilterHooks[] = $registeredHook;
                    $registeredIssueFilterHooks[] = $registeredHook;
                }

                $registeredCodebaseScanHooks = self::registerTargetedCallbacks(
                    $registry->getCodebaseScanHooks(),
                    $codebaseScanHooks,
                    $definition->identifier,
                    'codebase-scan hook',
                    static function (string $pattern): string {
                        if ($pattern === '' || str_contains($pattern, "\0")) {
                            throw new InvalidArgumentException(
                                'A codebase-scan target must be non-empty and cannot contain NUL.',
                            );
                        }

                        return $pattern;
                    },
                );

                $registeredNodeAnalysisHooks = self::registerTargetedCallbacks(
                    $registry->getNodeAnalysisHooks(),
                    $nodeAnalysisHooks,
                    $definition->identifier,
                    'analyzer node-analysis hook',
                    static fn(NodeKind $target): string => $target->value,
                );
                $registeredNodeAnalysisHooksByNodeKind = [];
                foreach ($registeredNodeAnalysisHooks as $registeredHook) {
                    foreach ($registeredHook->targets as $target) {
                        $registeredNodeAnalysisHooksByNodeKind[$target->value][] = $registeredHook;
                    }
                }

                $registeredMethodCallAnalysisHooks = self::registerTargetedCallbacks(
                    $registry->getMethodCallAnalysisHooks(),
                    $methodCallAnalysisHooks,
                    $definition->identifier,
                    'analyzer method-call analysis hook',
                    static fn(MethodTarget $target): string => (
                        strtolower($target->class) . '::' . strtolower($target->method)
                    ),
                );
                $registeredMethodCallAnalysisHooksByIndex = [];
                foreach ($registeredMethodCallAnalysisHooks as $registeredHook) {
                    $registeredMethodCallAnalysisHooksByIndex[$registeredHook->index] = $registeredHook;
                }

                $registeredClassLikeAnalysisHooks = self::registerTargetedCallbacks(
                    $registry->getClassLikeAnalysisHooks(),
                    $classLikeAnalysisHooks,
                    $definition->identifier,
                    'analyzer class-like analysis hook',
                    static fn(ClassLikeTarget $target): string => strtolower($target->ancestor),
                );
                $registeredClassLikeAnalysisHooksByIndex = [];
                foreach ($registeredClassLikeAnalysisHooks as $registeredHook) {
                    $registeredClassLikeAnalysisHooksByIndex[$registeredHook->index] = $registeredHook;
                }

                $registeredPlugins[] = new RegisteredPlugin(
                    count($registeredPlugins),
                    $registeredExtension->identifier,
                    $plugin,
                    $definition,
                    $registeredFunctionProviders,
                    $registeredMethodProviders,
                    $registeredFunctionThrowTypeProviders,
                    $registeredMethodThrowTypeProviders,
                    $registeredExpressionThrowTypeProviders,
                    $registeredFunctionAssertionProviders,
                    $registeredMethodAssertionProviders,
                    $registeredPropertyProviders,
                    $registeredPropertyInitializationProviders,
                    $registeredClassInitializerProviders,
                    $registry->getEntryPoints(),
                    $registry->getAttributedEntryPoints(),
                    $registry->getClassInitializers(),
                    $registry->getAttributedClassInitializers(),
                    $registeredIssueFilterHooks,
                    $registry->getInitializationHooks(),
                    $registeredCodebaseScanHooks,
                    $registry->getBeforeAnalysisHooks(),
                    $registry->getAfterFileAnalysisHooks(),
                    $registeredNodeAnalysisHooks,
                    $registeredNodeAnalysisHooksByNodeKind,
                    $registeredMethodCallAnalysisHooks,
                    $registeredMethodCallAnalysisHooksByIndex,
                    $registeredClassLikeAnalysisHooks,
                    $registeredClassLikeAnalysisHooksByIndex,
                    $registry->getAfterAnalysisHooks(),
                    $registry->shouldMemoizeProviders(),
                );
            }
        }

        $this->analyzerPlugins = $registeredPlugins;
        $this->functionReturnTypeProviders = $functionProviders;
        $this->methodReturnTypeProviders = $methodProviders;
        $this->functionThrowTypeProviders = $functionThrowTypeProviders;
        $this->methodThrowTypeProviders = $methodThrowTypeProviders;
        $this->expressionThrowTypeProviders = $expressionThrowTypeProviders;
        $this->functionAssertionProviders = $functionAssertionProviders;
        $this->methodAssertionProviders = $methodAssertionProviders;
        $this->propertyTypeProviders = $propertyProviders;
        $this->propertyInitializationProviders = $propertyInitializationProviders;
        $this->classInitializerProviders = $classInitializerProviders;
        $this->issueFilterHooks = $issueFilterHooks;
        $this->codebaseScanHooks = $codebaseScanHooks;
        $this->analyzerPluginsRegistered = true;
    }

    /**
     * @template TTarget
     * @template TCallback of CodebaseScanHook|TargetedProvider<TTarget>|TargetedAnalysisHook<TTarget>
     *
     * @param list<TCallback> $callbacks
     * @param list<RegisteredTargetedCallback<TCallback, TTarget>> $all
     * @param non-empty-string $plugin
     * @param non-empty-string $kind
     * @param null|Closure(TTarget): non-empty-string $targetKey
     *
     * @return list<RegisteredTargetedCallback<TCallback, TTarget>>
     */
    private static function registerTargetedCallbacks(
        array $callbacks,
        array &$all,
        string $plugin,
        string $kind,
        ?Closure $targetKey = null,
    ): array {
        $registered = [];
        foreach ($callbacks as $callback) {
            $targets = $callback->getTargets();
            // @mago-expect analysis:redundant-condition-given-docblock-type,docblock-type-contradiction
            if ($targets === []) {
                throw new InvalidArgumentException("A {$kind} in `{$plugin}` has no targets.");
            }

            if ($targetKey !== null) {
                $seen = [];
                foreach ($targets as $target) {
                    $key = $targetKey($target);
                    if (array_key_exists($key, $seen)) {
                        throw new InvalidArgumentException("A {$kind} in `{$plugin}` targets `{$key}` more than once.");
                    }
                    $seen[$key] = true;
                }
            }

            $requirements = [];
            if ($callback instanceof TargetedAnalysisHook) {
                /** @var TargetedAnalysisHook<TTarget> $hook */
                $hook = $callback;
                $requirements = $hook->getRequirements();
                $seen = [];
                foreach ($requirements as $requirement) {
                    if (array_key_exists($requirement->name, $seen)) {
                        throw new InvalidArgumentException(
                            "A {$kind} in `{$plugin}` requests `{$requirement->name}` more than once.",
                        );
                    }
                    $seen[$requirement->name] = true;
                }
            }

            $index = count($all);
            if ($index > 65_535) {
                throw new InvalidArgumentException("A worker cannot register more than 65,536 {$kind}s.");
            }

            $entry = new RegisteredTargetedCallback($index, $plugin, $callback, $targets, $requirements);
            $all[] = $entry;
            $registered[] = $entry;
        }

        return $registered;
    }

    /**
     * Serve requests until Mago closes the input stream or requests shutdown.
     *
     * Each request runs in its own Fiber. CPU-bound callbacks remain sequential,
     * while callbacks using cooperative Revolt I/O may interleave.
     *
     * @param resource|null $input
     * @param resource|null $output
     * @param int $maximumPayloadSize Maximum accepted frame payload in bytes.
     * @mago-expect lint:halstead
     */
    public function run(
        mixed $input = null,
        mixed $output = null,
        int $maximumPayloadSize = FrameCodec::DEFAULT_MAXIMUM_PAYLOAD_SIZE,
    ): void {
        $codec = new FrameCodec($maximumPayloadSize);
        $connectedInput = $input === null ? InputTransport::connect() : null;
        $reader = new ResourceReader($input ?? $connectedInput ?? STDIN);
        $writer = new ResourceWriter($output ?? STDOUT);
        $host = new HostClient($codec, $writer);

        /** @var array<int<0, max>, SignalCancellationToken> $requests */
        $requests = [];
        $outputBufferLevel = $this->captureAccidentalOutput();
        try {
            while (true) {
                $frame = $codec->read($reader);
                if ($frame === null) {
                    $this->cancelRequests($requests);
                    $host->fail(new ProtocolException('Mago closed the worker input stream.'));
                    return;
                }

                if ($frame->kind === FrameKind::Shutdown) {
                    $this->cancelRequests($requests);
                    $host->fail(new ProtocolException('Mago requested worker shutdown.'));
                    return;
                }

                if ($frame->kind === FrameKind::Cancel) {
                    if (array_key_exists($frame->id, $requests)) {
                        $requests[$frame->id]->cancel();
                    }

                    continue;
                }

                if ($host->accept($frame)) {
                    continue;
                }

                if ($frame->kind !== FrameKind::Request) {
                    throw new ProtocolException("Unexpected {$frame->kind->name} frame from Mago.");
                }

                if ($frame->flags !== 0 || $frame->parentId !== 0 || $frame->id === 0) {
                    throw new ProtocolException('A top-level Mago request contains invalid frame metadata.');
                }

                if (array_key_exists($frame->id, $requests)) {
                    throw new ProtocolException("Mago reused in-flight request identifier {$frame->id}.");
                }

                $cancellation = new SignalCancellationToken();
                $requests[$frame->id] = $cancellation;
                EventLoop::queue(function () use ($frame, $cancellation, $codec, $writer, $host, &$requests): void {
                    try {
                        $payload = $this->handleRequest($frame->payload, $frame->id, $host, $cancellation);
                        $response = $codec->encodeResponse($frame->id, $payload);
                    } catch (CancelledException) {
                        return;
                    } catch (Throwable $throwable) {
                        $this->writeThrowable($throwable);
                        $response = $codec->encodeResponse($frame->id, $throwable->getMessage(), Frame::ERROR_FLAG);
                    } finally {
                        unset($requests[$frame->id]);
                    }

                    $writer->write($response);
                });
            }
        } finally {
            $reader->close();
            $writer->close();
            if ($connectedInput !== null) {
                fclose($connectedInput);
            }
            while (ob_get_level() > $outputBufferLevel) {
                ob_end_flush();
            }
        }
    }

    /**
     * @param positive-int $requestId
     */
    private function handleRequest(
        string $payload,
        int $requestId,
        HostClient $host,
        CancellationTokenInterface $cancellation,
    ): string {
        if (strncmp($payload, 'MLNT', 4) === 0) {
            return $this->handleLinterRequest($payload, $cancellation);
        }

        if (strncmp($payload, 'MANA', 4) === 0) {
            return $this->handleAnalyzerRequest($payload, $requestId, $host, $cancellation);
        }

        if (strncmp($payload, 'MEXT', 4) === 0) {
            return $this->handleWorkerRequest($payload, $cancellation);
        }

        throw new ProtocolException('Unknown Mago extension capability protocol.');
    }

    private function handleWorkerRequest(string $payload, CancellationTokenInterface $cancellation): string
    {
        [$kind, $reader] = WorkerProtocol::readRequest($payload);
        if ($kind === WorkerProtocol::COLLECT_REQUEST) {
            $reader->finish();
            $payloads = [];
            foreach ($this->workerReducerIndices as $extensionIndex) {
                $cancellation->throwIfCancelled();
                $extension = $this->extensions[$extensionIndex];
                try {
                    $payloads[$extensionIndex] = $extension->workerReducer?->collect() ?? '';
                } catch (CancelledException $exception) {
                    throw $exception;
                } catch (Throwable $throwable) {
                    throw new ProtocolException(
                        "Worker reducer for extension `{$extension->identifier}` failed to collect: {$throwable->getMessage()}",
                        0,
                        $throwable,
                    );
                }
            }

            return WorkerProtocol::writeCollectResponse($payloads);
        }

        $payloadsByExtension = WorkerProtocol::readReduceRequest($reader, $this->workerReducerIndices);
        foreach ($this->workerReducerIndices as $extensionIndex) {
            $cancellation->throwIfCancelled();
            $extension = $this->extensions[$extensionIndex];
            try {
                $extension->workerReducer?->reduce(
                    new WorkerReductionContext($payloadsByExtension[$extensionIndex], $cancellation),
                );
            } catch (CancelledException $exception) {
                throw $exception;
            } catch (Throwable $throwable) {
                throw new ProtocolException(
                    "Worker reducer for extension `{$extension->identifier}` failed to reduce: {$throwable->getMessage()}",
                    0,
                    $throwable,
                );
            }
        }

        return WorkerProtocol::writeReduceResponse();
    }

    private function handleLinterRequest(string $payload, CancellationTokenInterface $cancellation): string
    {
        [$kind, $reader] = LinterProtocol::readRequest($payload);
        if ($kind === LinterProtocol::DESCRIBE_REQUEST) {
            [$this->phpVersion, $this->nodeKinds] = LinterProtocol::readDescribeRequest($reader);

            return LinterProtocol::writeDescribeResponse($this->extensions);
        }

        if ($kind !== LinterProtocol::LINT_FILE_REQUEST) {
            throw new ProtocolException("Unknown linter request kind {$kind}.");
        }

        $request = LinterProtocol::readLintRequest($reader, $this->phpVersion, $this->nodeKinds);
        if ($request->activeRules !== $this->activeRuleIndices) {
            $activeRulesByNodeKind = [];
            foreach ($request->activeRules as $ruleIndex) {
                $registeredRule = $this->rules[$ruleIndex] ?? null;
                if ($registeredRule === null) {
                    throw new ProtocolException("Mago requested unregistered linter rule index {$ruleIndex}.");
                }

                foreach ($registeredRule->definition->targets as $target) {
                    $activeRulesByNodeKind[$target->value][] = $registeredRule;
                }
            }

            $this->activeRuleIndices = $request->activeRules;
            $this->activeRulesByNodeKind = $activeRulesByNodeKind;
        }

        $reportedIssues = [];
        $targetIndex = 0;
        foreach ($request->file->getTargetNodes() as $node) {
            if (($targetIndex++ & 63) === 0) {
                $cancellation->throwIfCancelled();
            }

            $context = new LintContext($request->file, $node, $cancellation);
            foreach ($this->activeRulesByNodeKind[$node->kind->value] ?? [] as $registeredRule) {
                try {
                    $registeredRule->rule->lint($context);
                } catch (Throwable $throwable) {
                    $code = $registeredRule->definition->code;
                    throw new ProtocolException(
                        "Linter rule `{$code}` failed: {$throwable->getMessage()}",
                        0,
                        $throwable,
                    );
                }

                foreach ($context->issues as $issue) {
                    $reportedIssues[] = $registeredRule->index;
                    $reportedIssues[] = $issue;
                }

                $context->issues = [];
            }
        }

        return LinterProtocol::writeLintResponse($reportedIssues);
    }

    /**
     * @param positive-int $requestId
     *
     * @mago-expect lint:halstead
     */
    private function handleAnalyzerRequest(
        string $payload,
        int $requestId,
        HostClient $host,
        CancellationTokenInterface $cancellation,
    ): string {
        if (!$this->analyzerPluginsRegistered) {
            $this->registerAnalyzerPlugins();
        }

        [$kind, $reader] = AnalyzerProtocol::readRequest($payload);
        if ($kind === AnalyzerProtocol::DESCRIBE_REQUEST) {
            [$this->phpVersion, $this->strictArithmetic, $this->nodeKinds] =
                AnalyzerProtocol::readDescribeRequest($reader);

            return AnalyzerProtocol::writeDescribeResponse($this->extensions, $this->analyzerPlugins);
        }

        if ($kind === AnalyzerProtocol::INITIALIZE_REQUEST) {
            return $this->handleAnalyzerInitialization($reader, $cancellation);
        }

        if ($kind === AnalyzerProtocol::CODEBASE_SCAN_REQUEST) {
            return $this->handleCodebaseScanRequest($reader, $cancellation);
        }

        if ($kind === AnalyzerProtocol::EXPRESSION_THROW_TYPE_REQUEST) {
            $request = AnalyzerProtocol::readExpressionThrowTypeRequest($reader);
            if ($this->metadataCache === null || $this->metadataCache->generation !== $request->generation) {
                $this->metadataCache = new MetadataCache($request->generation);
            }

            $codebase = new Codebase($host, $requestId, $cancellation, $this->metadataCache);
            $types = new TypeComparator($host, $requestId, $cancellation, $this->metadataCache);
            $context = new ExpressionThrowTypeProviderContext(
                $this->phpVersion,
                $codebase,
                $types,
                $cancellation,
                $request->sourceFilePath,
                $request->span,
                $request->expression,
                $request->expressionType,
            );
            foreach ($request->providerIndices as $providerIndex) {
                $registered = $this->expressionThrowTypeProviders[$providerIndex] ?? null;
                if ($registered === null) {
                    throw new ProtocolException(
                        "Mago requested unregistered analyzer expression throw-type provider index {$providerIndex}.",
                    );
                }

                $cancellation->throwIfCancelled();
                try {
                    $exceptions = $registered->callback->getThrownExceptions($context);
                } catch (Throwable $throwable) {
                    throw new ProtocolException(
                        "Analyzer expression throw-type provider in `{$registered->plugin}` failed: {$throwable->getMessage()}",
                        0,
                        $throwable,
                    );
                }

                if ($exceptions !== null) {
                    return AnalyzerProtocol::writeThrowTypeResponse($exceptions);
                }
            }

            return AnalyzerProtocol::writeThrowTypeResponse(null);
        }

        if (
            $kind === AnalyzerProtocol::BEFORE_ANALYSIS_REQUEST
            || $kind === AnalyzerProtocol::AFTER_FILE_ANALYSIS_REQUEST
            || $kind === AnalyzerProtocol::AFTER_ANALYSIS_REQUEST
            || $kind === AnalyzerProtocol::AFTER_FILE_ANALYSIS_BATCH_REQUEST
        ) {
            return $this->handleAnalyzerLifecycleRequest($kind, $reader, $requestId, $host, $cancellation);
        }

        if ($kind === AnalyzerProtocol::PROPERTY_TYPE_REQUEST) {
            $request = AnalyzerProtocol::readPropertyTypeRequest($reader);
            if ($this->metadataCache === null || $this->metadataCache->generation !== $request->generation) {
                $this->metadataCache = new MetadataCache($request->generation);
            }

            $codebase = new Codebase($host, $requestId, $cancellation, $this->metadataCache);
            $types = new TypeComparator($host, $requestId, $cancellation, $this->metadataCache);
            foreach ($request->providerIndices as $providerIndex) {
                $registered = $this->propertyTypeProviders[$providerIndex] ?? null;
                if ($registered === null) {
                    throw new ProtocolException(
                        "Mago requested unregistered property type provider index {$providerIndex}.",
                    );
                }

                $cancellation->throwIfCancelled();
                try {
                    $type = $registered->callback->getPropertyType(
                        new PropertyTypeProviderContext(
                            $this->phpVersion,
                            $codebase,
                            $request->access,
                            $types,
                            $cancellation,
                        ),
                    );
                } catch (Throwable $throwable) {
                    throw new ProtocolException(
                        "Property type provider in `{$registered->plugin}` failed: {$throwable->getMessage()}",
                        0,
                        $throwable,
                    );
                }

                if ($type !== null) {
                    return AnalyzerProtocol::writePropertyTypeResponse($type);
                }
            }

            return AnalyzerProtocol::writePropertyTypeResponse(null);
        }

        if ($kind === AnalyzerProtocol::PROPERTY_INITIALIZATION_REQUEST) {
            $request = AnalyzerProtocol::readPropertyInitializationRequest($reader);
            if ($this->metadataCache === null || $this->metadataCache->generation !== $request->generation) {
                $this->metadataCache = new MetadataCache($request->generation);
            }

            $codebase = new Codebase($host, $requestId, $cancellation, $this->metadataCache);
            $types = new TypeComparator($host, $requestId, $cancellation, $this->metadataCache);
            foreach ($request->providerIndices as $providerIndex) {
                $registered = $this->propertyInitializationProviders[$providerIndex] ?? null;
                if ($registered === null) {
                    throw new ProtocolException(
                        "Mago requested unregistered property initialization provider index {$providerIndex}.",
                    );
                }

                $cancellation->throwIfCancelled();
                try {
                    $initialized = $registered->callback->isPropertyInitialized(
                        new PropertyInitializationProviderContext(
                            $this->phpVersion,
                            $codebase,
                            $request->declaringClass,
                            $request->property,
                            $types,
                            $cancellation,
                        ),
                    );
                } catch (Throwable $throwable) {
                    throw new ProtocolException(
                        "Property initialization provider in `{$registered->plugin}` failed: {$throwable->getMessage()}",
                        0,
                        $throwable,
                    );
                }

                if ($initialized) {
                    return AnalyzerProtocol::writePropertyInitializationResponse(true);
                }
            }

            return AnalyzerProtocol::writePropertyInitializationResponse(false);
        }

        if ($kind === AnalyzerProtocol::CLASS_INITIALIZER_REQUEST) {
            $request = AnalyzerProtocol::readClassInitializerRequest($reader);
            if ($this->metadataCache === null || $this->metadataCache->generation !== $request->generation) {
                $this->metadataCache = new MetadataCache($request->generation);
            }

            $codebase = new Codebase($host, $requestId, $cancellation, $this->metadataCache);
            $initializers = [];
            foreach ($request->providerIndices as $providerIndex) {
                $registered = $this->classInitializerProviders[$providerIndex] ?? null;
                if ($registered === null) {
                    throw new ProtocolException(
                        "Mago requested unregistered class initializer provider index {$providerIndex}.",
                    );
                }

                $cancellation->throwIfCancelled();
                try {
                    $provided = $registered->callback->getClassInitializers(
                        new ClassInitializerProviderContext(
                            $this->phpVersion,
                            $codebase,
                            $request->class,
                            $cancellation,
                        ),
                    );
                    foreach ($provided as $initializer) {
                        DefinitionName::assertIdentifier($initializer, 'A class initializer method name');
                        $initializers[$initializer] = $initializer;
                    }
                } catch (Throwable $throwable) {
                    throw new ProtocolException(
                        "Class initializer provider in `{$registered->plugin}` failed: {$throwable->getMessage()}",
                        0,
                        $throwable,
                    );
                }
            }

            return AnalyzerProtocol::writeClassInitializerResponse(array_values($initializers));
        }

        if ($kind === AnalyzerProtocol::ISSUE_FILTER_REQUEST) {
            $request = AnalyzerProtocol::readIssueFilterRequest($reader);
            if ($this->metadataCache === null || $this->metadataCache->generation !== $request->generation) {
                $this->metadataCache = new MetadataCache($request->generation);
            }

            $codebase = new Codebase($host, $requestId, $cancellation, $this->metadataCache);
            $types = new TypeComparator($host, $requestId, $cancellation, $this->metadataCache);
            $removed = [];
            foreach ($request->issues as $issueIndex => $issue) {
                $context = new IssueFilterContext(
                    $this->phpVersion,
                    $codebase,
                    $types,
                    $cancellation,
                    $request->file,
                    $request->contents,
                    $issue,
                );

                foreach ($request->hookIndices as $hookIndex) {
                    $registered = $this->issueFilterHooks[$hookIndex] ?? null;
                    if ($registered === null) {
                        throw new ProtocolException(
                            "Mago requested unregistered analyzer issue-filter hook index {$hookIndex}.",
                        );
                    }

                    if (
                        $context->issue->code === null
                        || !in_array($context->issue->code, $registered->targets, true)
                    ) {
                        continue;
                    }

                    $cancellation->throwIfCancelled();
                    try {
                        $decision = $registered->callback->filterIssue($context);
                    } catch (Throwable $throwable) {
                        throw new ProtocolException(
                            "Analyzer issue-filter hook in `{$registered->plugin}` failed: {$throwable->getMessage()}",
                            0,
                            $throwable,
                        );
                    }

                    if ($decision === IssueFilterDecision::Remove) {
                        $removed[] = $issueIndex;
                        break;
                    }
                }
            }

            return AnalyzerProtocol::writeIssueFilterResponse(count($request->issues), $removed);
        }

        if (
            $kind !== AnalyzerProtocol::RETURN_TYPE_REQUEST
            && $kind !== AnalyzerProtocol::CALLABLE_SIGNATURE_REQUEST
            && $kind !== AnalyzerProtocol::ASSERTION_REQUEST
            && $kind !== AnalyzerProtocol::THROW_TYPE_REQUEST
        ) {
            throw new ProtocolException("Unknown analyzer request kind {$kind}.");
        }

        $request = AnalyzerProtocol::readReturnTypeRequest($reader);
        if ($this->metadataCache === null || $this->metadataCache->generation !== $request->generation) {
            $this->metadataCache = new MetadataCache($request->generation);
        }
        $codebase = new Codebase($host, $requestId, $cancellation, $this->metadataCache);
        $types = new TypeComparator($host, $requestId, $cancellation, $this->metadataCache);
        if ($kind === AnalyzerProtocol::ASSERTION_REQUEST) {
            $providers = $request->invocation->kind === InvocationKind::Function
                ? $this->functionAssertionProviders
                : $this->methodAssertionProviders;
            $context = new AssertionProviderContext(
                $this->phpVersion,
                $codebase,
                $request->invocation,
                $types,
                $cancellation,
            );
            foreach ($request->providerIndices as $providerIndex) {
                $registered = $providers[$providerIndex] ?? null;
                if ($registered === null) {
                    throw new ProtocolException(
                        "Mago requested unregistered analyzer assertion provider index {$providerIndex}.",
                    );
                }

                $cancellation->throwIfCancelled();
                try {
                    $assertions = $registered->callback->getAssertions($context);
                } catch (Throwable $throwable) {
                    throw new ProtocolException(
                        "Analyzer assertion provider in `{$registered->plugin}` failed: {$throwable->getMessage()}",
                        0,
                        $throwable,
                    );
                }

                if ($assertions !== null && !$assertions->isEmpty()) {
                    return AnalyzerProtocol::writeAssertionResponse($assertions);
                }
            }

            return AnalyzerProtocol::writeAssertionResponse(null);
        }

        if ($kind === AnalyzerProtocol::THROW_TYPE_REQUEST) {
            $providers = $request->invocation->kind === InvocationKind::Function
                ? $this->functionThrowTypeProviders
                : $this->methodThrowTypeProviders;
            $context = new ThrowTypeProviderContext(
                $this->phpVersion,
                $codebase,
                $request->invocation,
                $types,
                $cancellation,
            );
            foreach ($request->providerIndices as $providerIndex) {
                $registered = $providers[$providerIndex] ?? null;
                if ($registered === null) {
                    throw new ProtocolException(
                        "Mago requested unregistered analyzer throw-type provider index {$providerIndex}.",
                    );
                }

                $cancellation->throwIfCancelled();
                try {
                    $exceptions = $registered->callback->getThrownExceptions($context);
                } catch (Throwable $throwable) {
                    throw new ProtocolException(
                        "Analyzer throw-type provider in `{$registered->plugin}` failed: {$throwable->getMessage()}",
                        0,
                        $throwable,
                    );
                }

                if ($exceptions !== null) {
                    return AnalyzerProtocol::writeThrowTypeResponse($exceptions);
                }
            }

            return AnalyzerProtocol::writeThrowTypeResponse(null);
        }

        $providers = $request->invocation->kind === InvocationKind::Function
            ? $this->functionReturnTypeProviders
            : $this->methodReturnTypeProviders;
        if ($kind === AnalyzerProtocol::CALLABLE_SIGNATURE_REQUEST) {
            $context = new CallableSignatureProviderContext(
                $this->phpVersion,
                $codebase,
                $request->invocation,
                $types,
                $cancellation,
            );
            foreach ($request->providerIndices as $providerIndex) {
                $registered = $providers[$providerIndex] ?? null;
                if ($registered === null) {
                    throw new ProtocolException(
                        "Mago requested unregistered analyzer provider index {$providerIndex}.",
                    );
                }

                $cancellation->throwIfCancelled();
                try {
                    if (!$registered->callback instanceof CallableSignatureProvider) {
                        throw new ProtocolException(
                            "Mago requested a callable signature from analyzer provider {$providerIndex}, but it does not advertise that capability.",
                        );
                    }

                    $signature = $registered->callback->getCallableSignature($context);
                    if ($signature !== null) {
                        return AnalyzerProtocol::writeCallableSignatureResponse($signature);
                    }
                } catch (Throwable $throwable) {
                    throw new ProtocolException(
                        "Analyzer provider in `{$registered->plugin}` failed: {$throwable->getMessage()}",
                        0,
                        $throwable,
                    );
                }
            }

            return AnalyzerProtocol::writeCallableSignatureResponse(null);
        }

        $context = new ReturnTypeProviderContext(
            $this->phpVersion,
            $codebase,
            $request->invocation,
            $types,
            $cancellation,
            $this->strictArithmetic,
        );
        foreach ($request->providerIndices as $providerIndex) {
            $registered = $providers[$providerIndex] ?? null;
            if ($registered === null) {
                throw new ProtocolException("Mago requested unregistered analyzer provider index {$providerIndex}.");
            }

            $cancellation->throwIfCancelled();
            try {
                $type = $registered->callback->getReturnType($context);
            } catch (Throwable $throwable) {
                throw new ProtocolException(
                    "Analyzer provider in `{$registered->plugin}` failed: {$throwable->getMessage()}",
                    0,
                    $throwable,
                );
            }

            if ($type !== null) {
                return AnalyzerProtocol::writeReturnTypeResponse($type);
            }
        }

        return AnalyzerProtocol::writeReturnTypeResponse(null);
    }

    private function handleAnalyzerInitialization(
        PayloadReader $reader,
        CancellationTokenInterface $cancellation,
    ): string {
        $pluginIndices = AnalyzerProtocol::readInitializationRequest($reader);
        $stubs = [];
        foreach ($pluginIndices as $pluginIndex) {
            $registered = $this->analyzerPlugins[$pluginIndex] ?? null;
            if ($registered === null) {
                throw new ProtocolException("Mago initialized unregistered analyzer plugin index {$pluginIndex}.");
            }

            $cancellation->throwIfCancelled();
            $context = new InitializationContext($this->phpVersion, $cancellation);
            try {
                foreach ($registered->initializationHooks as $hook) {
                    $hook->initialize($context);
                }
            } catch (Throwable $throwable) {
                throw new ProtocolException(
                    "Analyzer plugin `{$registered->definition->identifier}` failed to initialize: {$throwable->getMessage()}",
                    0,
                    $throwable,
                );
            }

            $stubs[$pluginIndex] = $context->getStubs();
        }

        return AnalyzerProtocol::writeInitializationResponse($stubs);
    }

    private function handleCodebaseScanRequest(PayloadReader $reader, CancellationTokenInterface $cancellation): string
    {
        [$firstBatch, $lastBatch, $activeHooks, $filesByHook] = AnalyzerProtocol::readCodebaseScanRequest(
            $reader,
            $this->phpVersion,
            $this->nodeKinds,
        );
        foreach ($activeHooks as $hookIndex) {
            $registered = $this->codebaseScanHooks[$hookIndex] ?? null;
            if ($registered === null) {
                throw new ProtocolException("Codebase-scan request targets unknown hook {$hookIndex}.");
            }
            $cancellation->throwIfCancelled();
            try {
                $registered->callback->scan(
                    new CodebaseScanContext(
                        $this->phpVersion,
                        $cancellation,
                        $filesByHook[$registered->index] ?? [],
                        $firstBatch,
                        $lastBatch,
                    ),
                );
            } catch (Throwable $throwable) {
                throw new ProtocolException(
                    "Codebase-scan hook in `{$registered->plugin}` failed: {$throwable->getMessage()}",
                    0,
                    $throwable,
                );
            }
        }

        return AnalyzerProtocol::writeCodebaseScanResponse();
    }

    /**
     * @param positive-int $requestId
     * @mago-expect lint:halstead
     */
    private function handleAnalyzerLifecycleRequest(
        int $kind,
        PayloadReader $reader,
        int $requestId,
        HostClient $host,
        CancellationTokenInterface $cancellation,
    ): string {
        $request = AnalyzerProtocol::readLifecycleRequest(
            $kind,
            $reader,
            $host,
            $requestId,
            $cancellation,
            $this->phpVersion,
            $this->nodeKinds,
        );
        if ($this->metadataCache === null || $this->metadataCache->generation !== $request->generation) {
            $this->metadataCache = new MetadataCache($request->generation);
        }
        $codebase = new Codebase($host, $requestId, $cancellation, $this->metadataCache);
        $types = new TypeComparator($host, $requestId, $cancellation, $this->metadataCache);
        $reportedIssues = [];
        $contributedReferences = [];
        $analyses = is_array($request->analysis) ? $request->analysis : [$request->analysis];
        foreach ($analyses as $analysis) {
            foreach ($request->pluginIndices as $pluginIndex) {
                $registered = $this->analyzerPlugins[$pluginIndex] ?? null;
                if ($registered === null) {
                    throw new ProtocolException("Mago requested unregistered analyzer plugin index {$pluginIndex}.");
                }

                $cancellation->throwIfCancelled();
                try {
                    $context = match ($kind) {
                        AnalyzerProtocol::BEFORE_ANALYSIS_REQUEST => new BeforeAnalysisContext(
                            $this->phpVersion,
                            $codebase,
                            $types,
                            $cancellation,
                        ),
                        AnalyzerProtocol::AFTER_FILE_ANALYSIS_REQUEST => new AfterFileAnalysisContext(
                            $this->phpVersion,
                            $codebase,
                            $types,
                            $cancellation,
                            $analysis instanceof FileAnalysis
                                ? $analysis
                                : throw new ProtocolException('An after-file request has no file analysis.'),
                        ),
                        AnalyzerProtocol::AFTER_FILE_ANALYSIS_BATCH_REQUEST => new AfterFileAnalysisContext(
                            $this->phpVersion,
                            $codebase,
                            $types,
                            $cancellation,
                            $analysis instanceof FileAnalysis
                                ? $analysis
                                : throw new ProtocolException('An after-file batch contains an invalid analysis.'),
                        ),
                        AnalyzerProtocol::AFTER_ANALYSIS_REQUEST => new AfterAnalysisContext(
                            $this->phpVersion,
                            $codebase,
                            $types,
                            $cancellation,
                            $analysis instanceof ProjectAnalysis
                                ? $analysis
                                : throw new ProtocolException('An after-analysis request has no project analysis.'),
                        ),
                        default => throw new ProtocolException("Unknown analyzer lifecycle request kind {$kind}."),
                    };

                    if ($context instanceof BeforeAnalysisContext) {
                        foreach ($registered->beforeAnalysisHooks as $hook) {
                            $hook->beforeAnalysis($context);
                        }
                    }

                    if ($context instanceof AfterFileAnalysisContext) {
                        foreach ($registered->afterFileAnalysisHooks as $hook) {
                            $hook->afterFileAnalysis($context);
                        }

                        $this->runNodeAnalysisHooks($registered, $context, $pluginIndex, $reportedIssues);
                    }

                    if ($context instanceof AfterAnalysisContext) {
                        foreach ($registered->afterAnalysisHooks as $hook) {
                            $hook->afterAnalysis($context);
                        }
                    }
                } catch (Throwable $throwable) {
                    $identifier = $registered->definition->identifier;
                    throw new ProtocolException(
                        "Analyzer lifecycle hook in `{$identifier}` failed: {$throwable->getMessage()}",
                        0,
                        $throwable,
                    );
                }

                foreach ($context->takeReportedIssues() as $issue) {
                    $reportedIssues[] = $pluginIndex;
                    $reportedIssues[] = $issue;
                    $reportedIssues[] = $context instanceof AfterFileAnalysisContext ? $context->analysis->file : null;
                }

                if ($context instanceof BeforeAnalysisContext || $context instanceof AfterFileAnalysisContext) {
                    $references = $context->references->takeReferences();
                    for ($index = 0, $count = count($references); $index < $count; $index += 3) {
                        $contributedReferences[] = $pluginIndex;
                        $contributedReferences[] = $references[$index];
                        $contributedReferences[] = $references[$index + 1];
                        $contributedReferences[] = $references[$index + 2];
                        $contributedReferences[] = $context instanceof AfterFileAnalysisContext
                            ? $context->analysis->file
                            : null;
                    }
                }
            }
        }

        return AnalyzerProtocol::writeLifecycleResponse($kind, $reportedIssues, $contributedReferences);
    }

    /**
     * @param int<0, 65535> $pluginIndex
     * @param list<int|ReportedIssue|string|null> $reportedIssues
     */
    private function runNodeAnalysisHooks(
        RegisteredPlugin $registered,
        AfterFileAnalysisContext $context,
        int $pluginIndex,
        array &$reportedIssues,
    ): void {
        if (
            $registered->nodeAnalysisHooks === []
            && $registered->methodCallAnalysisHooks === []
            && $registered->classLikeAnalysisHooks === []
            || !$context->analysis->hasNodeAnalysisTargets()
        ) {
            return;
        }

        $source = $context->analysis->getNodeSourceFile();
        $targetIndex = 0;
        foreach ($source->getTargetNodes() as $node) {
            if (($targetIndex++ & 63) === 0) {
                $context->cancellation->throwIfCancelled();
            }

            $hooks = $registered->nodeAnalysisHooksByNodeKind[$node->kind->value] ?? [];
            $data = $context->analysis->getNodeAnalysisData($targetIndex - 1);
            if ($hooks === [] && $data->targetedHookIndices === []) {
                continue;
            }

            $nodeContext = new NodeAnalysisContext($context, $source, $node, $data);
            foreach ($hooks as $hook) {
                $hook->callback->analyze($nodeContext);
                foreach ($nodeContext->takeReportedIssues() as $issue) {
                    $reportedIssues[] = $pluginIndex;
                    $reportedIssues[] = $issue;
                    $reportedIssues[] = $context->analysis->file;
                }
            }

            $targetedHooks = match ($node->kind) {
                NodeKind::Class_,
                NodeKind::Enum,
                NodeKind::Interface,
                NodeKind::Trait,
                    => $registered->classLikeAnalysisHooksByIndex,
                NodeKind::MethodCall,
                NodeKind::NullSafeMethodCall,
                NodeKind::StaticMethodCall,
                    => $registered->methodCallAnalysisHooksByIndex,
                default => [],
            };
            foreach ($data->targetedHookIndices as $hookIndex) {
                $hook = $targetedHooks[$hookIndex] ?? null;
                if ($hook === null) {
                    continue;
                }

                $hook->callback->analyze($nodeContext);
                foreach ($nodeContext->takeReportedIssues() as $issue) {
                    $reportedIssues[] = $pluginIndex;
                    $reportedIssues[] = $issue;
                    $reportedIssues[] = $context->analysis->file;
                }
            }
        }
    }

    /**
     * @param array<int<0, max>, SignalCancellationToken> $requests
     */
    private function cancelRequests(array $requests): void
    {
        foreach ($requests as $request) {
            $request->cancel();
        }
    }

    private function captureAccidentalOutput(): int
    {
        $level = ob_get_level();
        ob_start(static function (string $output): string {
            if ($output !== '' && defined('STDERR')) {
                fwrite(STDERR, $output);
            }

            return '';
        }, 1);

        return $level;
    }

    private function writeThrowable(Throwable $throwable): void
    {
        fwrite(STDERR, $throwable::class . ': ' . $throwable->getMessage() . "\n");
    }
}
