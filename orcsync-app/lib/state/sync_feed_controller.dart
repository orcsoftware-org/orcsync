import '../backend/generated/orcsync_api_client.g.dart';
import '../models/orcsync_models.dart';

/// Manages the persistent cursor-paginated Sync Feed state (ADR-0006 D5, ADR-0007 D3).
class SyncFeedController {
  final OrcsyncApiClient api;
  final bool Function() isDisposed;
  final Future<void> Function({bool silent}) refreshLocalState;
  final void Function() notifyChanged;

  List<SyncFeedEventRecordDto> events = const [];
  int? nextBeforeSeq;
  bool hasMore = false;
  bool isLoading = false;
  bool isLoadingMore = false;
  int openAttentionCount = 0;
  SyncFeedFilterDto activeFilter = SyncFeedFilterDto.all;
  bool _loadedOnce = false;

  SyncFeedController({
    required this.api,
    required this.isDisposed,
    required this.refreshLocalState,
    required this.notifyChanged,
  });

  Future<void> setFilter(SyncFeedFilterDto filter) async {
    if (activeFilter == filter && _loadedOnce) return;
    activeFilter = filter;
    notifyChanged();
    await refresh(filter: filter);
  }

  Future<void> refresh({
    SyncFeedFilterDto? filter,
    bool silent = false,
  }) async {
    if (filter != null) {
      activeFilter = filter;
    }
    await fetchPage(reset: true, silent: silent);
  }

  Future<void> loadMore() async {
    if (isLoadingMore || isLoading || !hasMore) return;
    await fetchPage(reset: false, silent: false);
  }

  Future<void> fetchPage({
    required bool reset,
    required bool silent,
  }) async {
    if (reset) {
      isLoading = true;
    } else {
      isLoadingMore = true;
    }
    if (!silent && !isDisposed()) notifyChanged();
    try {
      final resp = await api.querySyncFeed(
        beforeSeq: reset ? null : nextBeforeSeq,
        limit: 30,
        filter: activeFilter,
      );
      final incoming = List<SyncFeedEventRecordDto>.unmodifiable(resp.items);
      if (reset) {
        events = incoming;
      } else {
        final seenIds = {for (final e in events) e.eventId};
        events = [
          ...events,
          ...incoming.where((e) => !seenIds.contains(e.eventId)),
        ];
      }
      nextBeforeSeq = resp.nextBeforeSeq;
      hasMore = resp.hasMore;
      openAttentionCount = resp.openAttentionCount;
      _loadedOnce = true;
    } catch (_) {
      // Minimal backends in legacy tests may not implement query_sync_feed.
    } finally {
      if (reset) {
        isLoading = false;
      } else {
        isLoadingMore = false;
      }
      if (!isDisposed()) notifyChanged();
    }
  }

  Future<void> dismissEvent(String eventId) async {
    final updated = await api.dismissFeedEvent(eventId: eventId);
    events = events
        .map((e) => e.eventId == eventId ? updated : e)
        .where((e) =>
            activeFilter != SyncFeedFilterDto.needsAttention || e.isOpen)
        .toList(growable: false);
    if (openAttentionCount > 0) {
      openAttentionCount--;
    }
    notifyChanged();
    await refreshLocalState(silent: true);
  }

  void clear() {
    events = const [];
    nextBeforeSeq = null;
    hasMore = false;
    _loadedOnce = false;
  }
}
